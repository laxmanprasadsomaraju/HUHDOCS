"use client";
import { useCallback, useEffect, useRef, useState } from "react";
import { SCREENS, type ScreenId } from "@/lib/screens";

export type TourStep = { id: ScreenId; title: string; text: string };

/** Click-through tour of real product screenshots (no video, no mock-ups). */
export function Tour({ steps }: { steps: TourStep[] }) {
  const [i, setI] = useState(0);
  const live = useRef<HTMLDivElement>(null);
  const go = useCallback((n: number) => setI((n + steps.length) % steps.length), [steps.length]);
  const s = steps[i];
  const meta = SCREENS[s.id];
  useEffect(() => {
    // Preload the next screenshot so clicking forward feels instant.
    const next = steps[(i + 1) % steps.length];
    const img = new Image(); img.src = `/screens/${next.id}.webp`;
  }, [i, steps]);
  return (
    <div className="tour">
      <nav aria-label="Tour steps">
        <ol className="tour-steps">
          {steps.map((st, n) => (
            <li key={st.id + n}>
              <button type="button" aria-current={n === i ? "step" : undefined} onClick={() => go(n)}>
                <span className="n">{String(n + 1).padStart(2, "0")}</span><span>{st.title}</span>
              </button>
            </li>
          ))}
        </ol>
      </nav>
      <div>
        <figure className="shot" aria-labelledby="tour-title">
          <div className="shot-frame">
            <div className="shot-bar" aria-hidden="true"><span /><span /><span /></div>
            <img key={s.id} src={`/screens/${s.id}.webp`} alt={meta.alt} width={meta.w} height={meta.h} />
          </div>
        </figure>
        <div className="tour-caption" ref={live} aria-live="polite">
          <p className="tiny muted mb-0">Step {i + 1} of {steps.length}</p>
          <h2 id="tour-title" style={{ fontSize: "1.5rem" }}>{s.title}</h2>
          <p>{s.text}</p>
        </div>
        <div className="tour-controls">
          <button type="button" className="btn" onClick={() => go(i - 1)}>← Previous</button>
          <button type="button" className="btn primary" onClick={() => go(i + 1)}>{i === steps.length - 1 ? "Start again" : "Next →"}</button>
        </div>
      </div>
    </div>
  );
}
