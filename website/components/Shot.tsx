import { SCREENS, type ScreenId } from "@/lib/screens";

/** A real product screenshot from evidence/ (copied to public/screens/). */
export function Shot({ id, caption, priority = false, phone = false }: { id: ScreenId; caption?: string; priority?: boolean; phone?: boolean }) {
  const s = SCREENS[id];
  return (
    <figure className={`shot${phone ? " phone" : ""}`}>
      <div className="shot-frame">
        {!phone && <div className="shot-bar" aria-hidden="true"><span /><span /><span /></div>}
        <img src={`/screens/${id}.webp`} alt={s.alt} width={s.w} height={s.h} loading={priority ? "eager" : "lazy"} decoding="async" {...(priority ? { fetchPriority: "high" as const } : {})} />
      </div>
      {caption !== "" && <figcaption>{caption ?? s.caption}</figcaption>}
    </figure>
  );
}
