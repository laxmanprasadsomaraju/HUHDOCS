//! Report builder expressions: nested AND/OR filter groups and calculated fields.
//!
//! Nothing a user types is interpolated into SQL. Field names resolve through the dataset's
//! whitelist; operators come from a fixed set; values are bound parameters. Calculated fields
//! are parsed into an AST (numbers, measure names, + - * /, parentheses) and emitted using the
//! whitelisted measure expressions; division is wrapped in NULLIF to avoid divide-by-zero.
use serde_json::Value;

pub const MAX_DEPTH: usize = 4;
pub const MAX_CONDITIONS: usize = 40;

/// Compile a filter node into SQL. `dim` resolves a field name to a whitelisted SQL expression;
/// `binds` receives values; `offset` is the number of binds that precede ours ($1..$offset).
pub fn compile_filter(node: &Value, dim: &dyn Fn(&str) -> Result<String, String>, binds: &mut Vec<String>, offset: usize) -> Result<String, String> {
    let mut count = 0;
    walk(node, dim, binds, offset, 0, &mut count)
}

fn walk(node: &Value, dim: &dyn Fn(&str) -> Result<String, String>, binds: &mut Vec<String>, offset: usize, depth: usize, count: &mut usize) -> Result<String, String> {
    if depth > MAX_DEPTH { return Err(format!("filter groups nest deeper than {MAX_DEPTH} levels")); }
    if let Some(conds) = node.get("conditions").and_then(|c| c.as_array()) {
        let joiner = match node.get("op").and_then(|o| o.as_str()).unwrap_or("and") { "and" => " AND ", "or" => " OR ", o => return Err(format!("group operator must be and/or, got '{o}'")) };
        if conds.is_empty() { return Ok("TRUE".into()); }
        let parts: Result<Vec<String>, String> = conds.iter().map(|c| walk(c, dim, binds, offset, depth + 1, count)).collect();
        let negate = node.get("not").and_then(|n| n.as_bool()).unwrap_or(false);
        let s = format!("({})", parts?.join(joiner));
        return Ok(if negate { format!("NOT {s}") } else { s });
    }
    *count += 1;
    if *count > MAX_CONDITIONS { return Err(format!("at most {MAX_CONDITIONS} conditions")); }
    let field = node.get("field").and_then(|f| f.as_str()).ok_or("condition needs a field")?;
    let e = dim(field)?;
    let op = node.get("op").and_then(|o| o.as_str()).unwrap_or("eq");
    let mut bind = |v: &Value| -> usize { binds.push(v.as_str().map(String::from).unwrap_or_else(|| v.to_string())); offset + binds.len() };
    let val = node.get("value").cloned().unwrap_or(Value::Null);
    Ok(match op {
        "eq" => { let n = bind(&val); format!("({e})::text = ${n}") }
        "neq" => { let n = bind(&val); format!("({e})::text IS DISTINCT FROM ${n}") }
        "contains" => { let n = bind(&val); format!("({e})::text ILIKE '%' || ${n} || '%'") }
        "starts_with" => { let n = bind(&val); format!("({e})::text ILIKE ${n} || '%'") }
        "in" => { let n = bind(&match &val { Value::Array(a) => Value::String(a.iter().map(|x| x.as_str().map(String::from).unwrap_or(x.to_string())).collect::<Vec<_>>().join(",")), v => v.clone() }); format!("({e})::text = ANY(string_to_array(${n}, ','))") }
        "gt" | "gte" | "lt" | "lte" => {
            let num = val.as_f64().or_else(|| val.as_str().and_then(|s| s.parse().ok())).ok_or(format!("'{field}' {op} needs a number"))?;
            let n = bind(&Value::String(num.to_string()));
            let sym = match op { "gt" => ">", "gte" => ">=", "lt" => "<", _ => "<=" };
            format!("NULLIF(({e})::text,'')::numeric {sym} ${n}::numeric")
        }
        "is_empty" => format!("(({e}) IS NULL OR ({e})::text IN ('', '—'))"),
        "not_empty" => format!("(({e}) IS NOT NULL AND ({e})::text NOT IN ('', '—'))"),
        o => return Err(format!("unsupported operator '{o}'")),
    })
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr { Num(f64), Ref(String), Bin(Box<Expr>, char, Box<Expr>), Neg(Box<Expr>) }

/// Parse a calculated-field formula such as `(completed / count) * 100`.
pub fn parse_formula(src: &str) -> Result<Expr, String> {
    if src.len() > 300 { return Err("formula too long".into()); }
    let toks = tokenize(src)?; let mut p = 0;
    let e = expr(&toks, &mut p)?;
    if p != toks.len() { return Err(format!("unexpected '{}'", toks[p])); }
    Ok(e)
}
fn tokenize(s: &str) -> Result<Vec<String>, String> {
    let mut out = vec![]; let cs: Vec<char> = s.chars().collect(); let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        if c.is_whitespace() { i += 1; continue; }
        if "+-*/()".contains(c) { out.push(c.to_string()); i += 1; continue; }
        if c.is_ascii_digit() || c == '.' { let st = i; while i < cs.len() && (cs[i].is_ascii_digit() || cs[i] == '.') { i += 1; } out.push(cs[st..i].iter().collect()); continue; }
        if c.is_ascii_alphabetic() || c == '_' { let st = i; while i < cs.len() && (cs[i].is_ascii_alphanumeric() || cs[i] == '_') { i += 1; } out.push(cs[st..i].iter().collect()); continue; }
        return Err(format!("invalid character '{c}' in formula"));
    }
    if out.is_empty() { return Err("formula is empty".into()); }
    Ok(out)
}
fn expr(t: &[String], p: &mut usize) -> Result<Expr, String> {
    let mut l = term(t, p)?;
    while *p < t.len() && (t[*p] == "+" || t[*p] == "-") { let op = t[*p].chars().next().unwrap(); *p += 1; let r = term(t, p)?; l = Expr::Bin(Box::new(l), op, Box::new(r)); }
    Ok(l)
}
fn term(t: &[String], p: &mut usize) -> Result<Expr, String> {
    let mut l = factor(t, p)?;
    while *p < t.len() && (t[*p] == "*" || t[*p] == "/") { let op = t[*p].chars().next().unwrap(); *p += 1; let r = factor(t, p)?; l = Expr::Bin(Box::new(l), op, Box::new(r)); }
    Ok(l)
}
fn factor(t: &[String], p: &mut usize) -> Result<Expr, String> {
    let tok = t.get(*p).ok_or("formula ends unexpectedly")?.clone(); *p += 1;
    if tok == "(" { let e = expr(t, p)?; if t.get(*p).map(|x| x.as_str()) != Some(")") { return Err("missing ')'".into()); } *p += 1; return Ok(e); }
    if tok == "-" { return Ok(Expr::Neg(Box::new(factor(t, p)?))); }
    if let Ok(n) = tok.parse::<f64>() { return Ok(Expr::Num(n)); }
    if tok.chars().next().map(|c| c.is_ascii_alphabetic() || c == '_').unwrap_or(false) { return Ok(Expr::Ref(tok)); }
    Err(format!("unexpected '{tok}'"))
}

/// Emit SQL for a formula; `measure` resolves a metric name to its whitelisted aggregate SQL.
pub fn formula_sql(e: &Expr, measure: &dyn Fn(&str) -> Result<String, String>) -> Result<String, String> {
    Ok(match e {
        Expr::Num(n) => format!("{n}::numeric"),
        Expr::Ref(r) => format!("({})::numeric", measure(r)?),
        Expr::Neg(x) => format!("(-{})", formula_sql(x, measure)?),
        Expr::Bin(a, '/', b) => format!("({} / NULLIF({}, 0))", formula_sql(a, measure)?, formula_sql(b, measure)?),
        Expr::Bin(a, op, b) => format!("({} {op} {})", formula_sql(a, measure)?, formula_sql(b, measure)?),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn dim(f: &str) -> Result<String, String> { match f { "status" => Ok("d.status".into()), "owner" => Ok("u.name".into()), "value" => Ok("k.value".into()), _ => Err(format!("unknown field '{f}'")) } }
    fn mea(m: &str) -> Result<String, String> { match m { "count" => Ok("count(*)".into()), "completed" => Ok("count(*) FILTER (WHERE d.status='completed')".into()), _ => Err(format!("unknown measure '{m}'")) } }
    #[test] fn nested_and_or() {
        let mut b = vec![];
        let s = compile_filter(&json!({"op":"and","conditions":[{"field":"status","op":"eq","value":"sent"},{"op":"or","conditions":[{"field":"owner","op":"contains","value":"ann"},{"field":"value","op":"gte","value":1000}]}]}), &dim, &mut b, 3).unwrap();
        assert_eq!(s, "((d.status)::text = $4 AND ((u.name)::text ILIKE '%' || $5 || '%' OR NULLIF((k.value)::text,'')::numeric >= $6::numeric))");
        assert_eq!(b, vec!["sent", "ann", "1000"]);
    }
    #[test] fn values_never_interpolated() { let mut b = vec![]; let s = compile_filter(&json!({"field":"status","op":"eq","value":"x'; DROP TABLE users;--"}), &dim, &mut b, 0).unwrap(); assert!(!s.contains("DROP")); assert_eq!(b[0], "x'; DROP TABLE users;--"); }
    #[test] fn unknown_field_and_op_rejected() { let mut b = vec![]; assert!(compile_filter(&json!({"field":"password_hash","op":"eq","value":"x"}), &dim, &mut b, 0).is_err()); assert!(compile_filter(&json!({"field":"status","op":"; DROP","value":"x"}), &dim, &mut b, 0).is_err()); assert!(compile_filter(&json!({"op":"xor","conditions":[]}), &dim, &mut b, 0).is_err()); }
    #[test] fn depth_and_count_limits() {
        let mut n = json!({"field":"status","op":"eq","value":"a"}); for _ in 0..6 { n = json!({"op":"and","conditions":[n]}); }
        let mut b = vec![]; assert!(compile_filter(&n, &dim, &mut b, 0).unwrap_err().contains("deeper"));
        let many: Vec<Value> = (0..41).map(|_| json!({"field":"status","op":"eq","value":"a"})).collect();
        assert!(compile_filter(&json!({"op":"or","conditions": many}), &dim, &mut vec![], 0).unwrap_err().contains("at most"));
    }
    #[test] fn not_group_and_empty_ops() { let mut b = vec![]; let s = compile_filter(&json!({"op":"and","not":true,"conditions":[{"field":"owner","op":"is_empty"}]}), &dim, &mut b, 0).unwrap(); assert!(s.starts_with("NOT ((")); assert!(b.is_empty()); }
    #[test] fn numeric_op_requires_number() { assert!(compile_filter(&json!({"field":"value","op":"gt","value":"abc"}), &dim, &mut vec![], 0).is_err()); }
    #[test] fn in_accepts_array() { let mut b = vec![]; compile_filter(&json!({"field":"status","op":"in","value":["sent","viewed"]}), &dim, &mut b, 0).unwrap(); assert_eq!(b[0], "sent,viewed"); }
    #[test] fn formula_precedence() { assert_eq!(parse_formula("completed / count * 100").unwrap(), Expr::Bin(Box::new(Expr::Bin(Box::new(Expr::Ref("completed".into())), '/', Box::new(Expr::Ref("count".into())))), '*', Box::new(Expr::Num(100.0)))); }
    #[test] fn formula_sql_safe_division() { let s = formula_sql(&parse_formula("(completed / count) * 100").unwrap(), &mea).unwrap(); assert!(s.contains("NULLIF((count(*))::numeric, 0)")); }
    #[test] fn formula_errors() {
        for bad in ["", "count +", "(count", "count; drop", "count count", "1 + password_hash"] {
            let r = parse_formula(bad).and_then(|e| formula_sql(&e, &mea)); assert!(r.is_err(), "{bad} should fail");
        }
    }
    #[test] fn unary_minus() { assert!(formula_sql(&parse_formula("-count + 2").unwrap(), &mea).unwrap().starts_with("((-")); }
}
