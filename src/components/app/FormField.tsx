import type { ReactNode } from "react";
import { Label } from "@/components/ui/label";

export default function FormField({
  label, hint, htmlFor, children,
}: { label: string; hint?: string; htmlFor?: string; children: ReactNode }) {
  return (
    <div className="grid min-w-0 grid-cols-[minmax(0,1fr)] gap-1.5">
      <Label htmlFor={htmlFor}>
        {label}
        {hint && <span className="font-normal text-muted-foreground">{hint}</span>}
      </Label>
      {children}
    </div>
  );
}
