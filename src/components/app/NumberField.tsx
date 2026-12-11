import { useEffect, useState, type ComponentProps } from "react";
import { Input } from "@/components/ui/input";

const parse = (text: string): number | null => {
  const t = text.trim().replace(",", ".");
  if (t === "") return null;
  const n = Number(t);
  return Number.isFinite(n) ? n : NaN;
};

/**
 * Number input that keeps what the user typed ("7." or an empty box) instead of
 * re-formatting it on every keystroke. `onChange` gets null for an empty field.
 */
export default function NumberField({
  value, onChange, onCommit, ...rest
}: {
  value: number | null;
  onChange?: (v: number | null) => void;
  /** Called on blur / Enter with the final value. */
  onCommit?: (v: number | null) => void;
} & Omit<ComponentProps<typeof Input>, "value" | "onChange" | "type">) {
  const [text, setText] = useState(value === null ? "" : String(value));
  useEffect(() => {
    if (parse(text) !== value) setText(value === null ? "" : String(value));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [value]);

  return (
    <Input
      {...rest}
      type="number"
      inputMode="decimal"
      value={text}
      onChange={(e) => {
        setText(e.target.value);
        const n = parse(e.target.value);
        if (n === null || !Number.isNaN(n)) onChange?.(n);
      }}
      onBlur={(e) => {
        const n = parse(text);
        onCommit?.(n === null || !Number.isNaN(n) ? n : value);
        rest.onBlur?.(e);
      }}
      onKeyDown={(e) => {
        if (e.key === "Enter") (e.target as HTMLInputElement).blur();
        rest.onKeyDown?.(e);
      }}
    />
  );
}
