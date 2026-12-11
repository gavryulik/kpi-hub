import { beforeEach, describe, expect, it, vi } from "vitest";

const api = vi.hoisted(() => ({ openSubmitUndo: vi.fn(async () => {}), undoSubmit: vi.fn(async () => {}) }));
const toast = vi.hoisted(() => Object.assign(vi.fn(), { success: vi.fn(), error: vi.fn() }));
const changed = vi.hoisted(() => vi.fn());
vi.mock("./api", () => ({ api, errorMessage: (e: Error) => e.message }));
vi.mock("sonner", () => ({ toast }));
vi.mock("./events", () => ({ gradingChanged: { emit: changed } }));

import { offerSubmitUndo } from "./submitUndo";

const action = () => toast.mock.calls[0][1].action;

describe("taking «Здано» back", () => {
  beforeEach(() => vi.clearAllMocks());

  it("opens the window and offers it for 8 seconds", async () => {
    await offerSubmitUndo(7);
    expect(api.openSubmitUndo).toHaveBeenCalledWith(7);
    expect(toast.mock.calls[0][0]).toBe("Позначено як здано");
    expect(toast.mock.calls[0][1].duration).toBe(8000);
    expect(action().label).toBe("Скасувати");
    expect(api.undoSubmit).not.toHaveBeenCalled();
  });
  it("the button gives the old state back and refreshes the screens", async () => {
    await offerSubmitUndo(7);
    await action().onClick();
    expect(api.undoSubmit).toHaveBeenCalledWith(7);
    expect(changed).toHaveBeenCalled();
  });
  it("says why when it is too late", async () => {
    api.undoSubmit.mockRejectedValueOnce(new Error("Час на скасування минув."));
    await offerSubmitUndo(7);
    await action().onClick();
    expect(toast.error).toHaveBeenCalledWith("Час на скасування минув.");
    expect(changed).not.toHaveBeenCalled();
  });
});
