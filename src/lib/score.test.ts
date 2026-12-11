import { describe, expect, it } from "vitest";
import { becameSubmitted, scoreTarget } from "./score";
import type { GradingSummary } from "./types";

const slot = (assignmentId: number, extra = false) => ({ assignmentId, extra });
const summary = { items: [{ name: "Семінар 1", maxPoints: 8, slots: [slot(1), slot(2, true)] }] } as unknown as GradingSummary;

describe("asking for points", () => {
  it("only on the change to «Здано»", () => {
    expect(becameSubmitted("todo", "submitted")).toBe(true);
    expect(becameSubmitted(null, "submitted")).toBe(true); // created as submitted
    expect(becameSubmitted("submitted", "submitted")).toBe(false);
    expect(becameSubmitted("todo", "done")).toBe(false);
  });
  it("only for a work that counts for an element", () => {
    expect(scoreTarget(summary, 1)).toEqual({ itemName: "Семінар 1", max: 8 });
    expect(scoreTarget(summary, 2)).toBeNull(); // beyond the element's count
    expect(scoreTarget(summary, 3)).toBeNull();
    expect(scoreTarget(null, 1)).toBeNull();
  });
});
