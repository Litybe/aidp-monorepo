import type { ReactNode } from "react";
import type { GateContextData } from "../api/types/flows";
import { Pill } from "./ui/Pill";

const text = (value: unknown): string => {
  if (value == null) return "";
  if (typeof value === "string") return value;
  if (typeof value === "object") {
    const o = value as Record<string, unknown>;
    for (const k of ["title", "description", "message", "reason"])
      if (typeof o[k] === "string") return o[k] as string;
  }
  return JSON.stringify(value);
};
const asArray = (value: unknown): unknown[] =>
  Array.isArray(value) ? value : value == null ? [] : [value];
const list = (value: unknown): string[] =>
  asArray(value)
    .map((v) => text(v).trim())
    .filter(Boolean);

function Section({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div>
      <p className="text-[0.6875rem] font-semibold tracking-wide text-ink-faint uppercase">
        {label}
      </p>
      {children}
    </div>
  );
}
const Items = ({ items }: { items: string[] }) => (
  <ul className="list-disc space-y-0.5 pl-5 text-ink-soft">
    {items.map((item, i) => (
      <li key={i}>{item}</li>
    ))}
  </ul>
);

/** What a human gate asks: the action to approve, why it waits, and what it fixes. */
export function GateContext({
  prompt,
  context,
  outputs,
}: {
  prompt?: string | null | undefined;
  context?: GateContextData | null | undefined;
  outputs?: Record<string, unknown> | undefined;
}) {
  const c = context ?? {};
  const field = (v: unknown) => text(v).trim();
  const blocked = field(c.blocked_reason ?? outputs?.["blocked_reason"]);
  const verdict = field(c.verdict);
  const summary = field(c.summary);
  // « decision : reason (stage) », the same line as the desk.
  const escalations = list(c.escalations ?? outputs?.["escalations"]).length
    ? asArray(c.escalations ?? outputs?.["escalations"])
        .map((e) => {
          if (!e || typeof e !== "object") return field(e);
          const x = e as Record<string, unknown>;
          const str = (k: string) =>
            typeof x[k] === "string" ? (x[k] as string).trim() : "";
          const head = [str("decision"), str("reason")].filter(Boolean).join(" : ");
          if (!head) return field(e);
          return str("stage") ? `${head} (${str("stage")})` : head;
        })
        .filter(Boolean)
    : [];
  const issues = list(c.spec_issues);
  const findings = list(c.findings);
  const followUps = list(c.follow_ups);
  if (
    !prompt &&
    !verdict &&
    !blocked &&
    !escalations.length &&
    !issues.length &&
    !findings.length &&
    !summary &&
    !followUps.length
  )
    return null;
  return (
    <div className="mt-2 space-y-2 text-sm">
      {prompt ? (
        <Section label="Action à approuver">
          <p className="text-ink-soft">{prompt}</p>
        </Section>
      ) : null}
      {verdict ? (
        <Section label="Verdict">
          <Pill tone="warn">{verdict}</Pill>
        </Section>
      ) : null}
      {blocked ? (
        <Section label="Raison du blocage">
          <p className="text-ink-soft">{blocked}</p>
        </Section>
      ) : null}
      {issues.length ? (
        <Section label="À corriger">
          <Items items={issues} />
        </Section>
      ) : null}
      {escalations.length ? (
        <Section label="Escalade">
          <Items items={escalations} />
        </Section>
      ) : null}
      {findings.length ? (
        <Section label="Constats">
          <Items items={findings} />
        </Section>
      ) : null}
      {summary ? (
        <Section label="Résumé">
          <p className="text-ink-soft">{summary}</p>
        </Section>
      ) : null}
      {followUps.length ? (
        <Section label="Suivis">
          <Items items={followUps} />
        </Section>
      ) : null}
    </div>
  );
}
