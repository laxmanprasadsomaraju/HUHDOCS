import Link from "next/link";
export default function NotFound() {
  return (
    <section className="section"><div className="wrap narrow">
      <h1>Page not found</h1>
      <p className="lead">That page doesn’t exist. Try the <Link href="/">home page</Link>, the <Link href="/help/">help centre</Link> or <Link href="/contact/">contact us</Link>.</p>
    </div></section>
  );
}
