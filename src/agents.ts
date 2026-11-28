import type { AgentSession, Light } from "./types";

const LIGHT_ORDER: Light[] = ["red", "yellow", "green"];

export interface AgentStrings {
  dragHint: string;
  awaiting: string;
}

/** Short text shown under an agent's light. */
export function agentLabel(session: AgentSession): string {
  if (session.label) {
    return session.label;
  }
  if (session.source && session.source !== "hook") {
    return session.source;
  }
  return session.id.slice(0, 8);
}

export function agentTooltip(session: AgentSession, strings: AgentStrings): string {
  const status = session.awaiting_input ? strings.awaiting : session.reason || session.state;
  const parts = [agentLabel(session)];
  if (session.source && session.source !== agentLabel(session)) {
    parts.push(session.source);
  }
  parts.push(status);
  return `${parts.join(" · ")}\n${strings.dragHint}`;
}

function buildAgent(): HTMLElement {
  const agent = document.createElement("div");
  agent.className = "agent";

  const housing = document.createElement("div");
  housing.className = "housing agent-housing";
  for (const light of LIGHT_ORDER) {
    const stack = document.createElement("div");
    stack.className = "light-stack";
    const halo = document.createElement("span");
    halo.className = "light-halo";
    halo.setAttribute("aria-hidden", "true");
    const lens = document.createElement("div");
    lens.className = `light ${light}`;
    // Not `data-light`: genius / awaiting-input code targets the main housing's lights.
    lens.dataset.agentLight = light;
    stack.append(halo, lens);
    housing.append(stack);
  }

  const label = document.createElement("span");
  label.className = "agent-label";

  agent.append(housing, label);
  return agent;
}

function updateAgent(el: HTMLElement, session: AgentSession, strings: AgentStrings): void {
  const housing = el.querySelector<HTMLElement>(".agent-housing")!;
  housing.classList.toggle("awaiting-input", session.awaiting_input);
  housing.title = agentTooltip(session, strings);
  housing.querySelectorAll<HTMLElement>("[data-agent-light]").forEach((lens) => {
    lens.classList.toggle(
      "active",
      !session.awaiting_input && lens.dataset.agentLight === session.state,
    );
  });
  el.querySelector<HTMLElement>(".agent-label")!.textContent = agentLabel(session);
}

/**
 * Render one traffic light per session into `container`, reusing existing
 * nodes (keyed by session id) so CSS animations don't restart on every update.
 */
export function renderAgents(
  container: HTMLElement,
  sessions: AgentSession[],
  strings: AgentStrings,
): void {
  const existing = new Map<string, HTMLElement>();
  container.querySelectorAll<HTMLElement>(".agent").forEach((el) => {
    existing.set(el.dataset.session ?? "", el);
  });

  const wanted = new Set(sessions.map((s) => s.id));
  for (const [id, el] of existing) {
    if (!wanted.has(id)) {
      el.remove();
      existing.delete(id);
    }
  }

  sessions.forEach((session, index) => {
    let el = existing.get(session.id);
    if (!el) {
      el = buildAgent();
      el.dataset.session = session.id;
    }
    updateAgent(el, session, strings);
    if (container.children[index] !== el) {
      container.insertBefore(el, container.children[index] ?? null);
    }
  });
}
