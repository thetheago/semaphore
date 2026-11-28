import { describe, expect, it } from "vitest";
import { agentLabel, renderAgents } from "./agents";
import type { AgentSession } from "./types";

const strings = { dragHint: "drag", awaiting: "waiting" };

function session(overrides: Partial<AgentSession>): AgentSession {
  return {
    id: "abcdef123456",
    source: "claude-code",
    label: "",
    state: "yellow",
    reason: "thinking",
    awaiting_input: false,
    ...overrides,
  };
}

describe("agentLabel", () => {
  it("prefers the project label", () => {
    expect(agentLabel(session({ label: "api" }))).toBe("api");
  });

  it("falls back to source, then a short id", () => {
    expect(agentLabel(session({}))).toBe("claude-code");
    expect(agentLabel(session({ source: "hook" }))).toBe("abcdef12");
  });
});

describe("renderAgents", () => {
  it("renders one housing per session with the active light", () => {
    const container = document.createElement("div");
    renderAgents(
      container,
      [
        session({ id: "a", label: "api", state: "red" }),
        session({ id: "b", label: "web", state: "green", awaiting_input: true }),
      ],
      strings,
    );

    const agents = container.querySelectorAll<HTMLElement>(".agent");
    expect(agents).toHaveLength(2);
    expect(agents[0]!.querySelector(".light.red")!.classList.contains("active")).toBe(true);
    expect(agents[0]!.querySelector(".agent-label")!.textContent).toBe("api");
    expect(agents[1]!.querySelector(".housing")!.classList.contains("awaiting-input")).toBe(true);
    expect(agents[1]!.querySelectorAll(".light.active")).toHaveLength(0);
    // Must not collide with the main housing's `data-light` lenses.
    expect(container.querySelectorAll("[data-light]")).toHaveLength(0);
  });

  it("reuses nodes by session id and removes ended sessions", () => {
    const container = document.createElement("div");
    renderAgents(container, [session({ id: "a" }), session({ id: "b" })], strings);
    const nodeB = container.querySelector('[data-session="b"]');

    renderAgents(container, [session({ id: "b", state: "red" })], strings);

    const agents = container.querySelectorAll(".agent");
    expect(agents).toHaveLength(1);
    expect(agents[0]).toBe(nodeB);
    expect(nodeB!.querySelector(".light.red")!.classList.contains("active")).toBe(true);
  });
});
