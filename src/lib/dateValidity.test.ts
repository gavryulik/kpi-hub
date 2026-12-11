import { describe, expect, it } from "vitest";
import { dateValidityMessage } from "./dateValidity";

const validity = (over: Partial<ValidityState> = {}) =>
  ({ badInput: false, valueMissing: false, rangeOverflow: false, rangeUnderflow: false, ...over }) as ValidityState;

describe("dateValidityMessage (BUG-05)", () => {
  it("a half-filled date asks for the full date, in Ukrainian", () => {
    expect(dateValidityMessage("date", validity({ badInput: true }))).toBe("Вкажіть повну дату");
    expect(dateValidityMessage("date", validity({ valueMissing: true }))).toBe("Вкажіть повну дату");
  });
  it("a half-filled time asks for the full time", () => {
    expect(dateValidityMessage("time", validity({ badInput: true }))).toBe("Вкажіть повний час");
  });
  it("a date outside min / max", () => {
    expect(dateValidityMessage("date", validity({ rangeOverflow: true }))).toBe("Дата поза дозволеним проміжком");
    expect(dateValidityMessage("date", validity({ rangeUnderflow: true }))).toBe("Дата поза дозволеним проміжком");
  });
  it("leaves other inputs to the browser", () => {
    expect(dateValidityMessage("text", validity({ valueMissing: true }))).toBe("");
    expect(dateValidityMessage(undefined, validity({ badInput: true }))).toBe("");
  });
});
