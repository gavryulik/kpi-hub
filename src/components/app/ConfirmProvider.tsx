import { createContext, useCallback, useContext, useMemo, useRef, useState, type ReactNode } from "react";
import {
  AlertDialog, AlertDialogAction, AlertDialogCancel, AlertDialogContent,
  AlertDialogDescription, AlertDialogFooter, AlertDialogHeader, AlertDialogTitle,
} from "@/components/ui/alert-dialog";
import { Button } from "@/components/ui/button";
import { t } from "@/i18n/uk";

export interface ConfirmOptions {
  title: string;
  /** Defaults to «Цю дію не можна скасувати.» */
  description?: string;
  /** Defaults to «Видалити». */
  confirmLabel?: string;
  destructive?: boolean;
  /** A second, non-destructive way forward (used by `choose`), e.g. «Залишити роботи». */
  secondaryLabel?: string;
}

export type Choice = "confirm" | "secondary" | "cancel";

type ConfirmFn = (o: ConfirmOptions) => Promise<boolean>;
type ChooseFn = (o: ConfirmOptions) => Promise<Choice>;

const Ctx = createContext<{ confirm: ConfirmFn; choose: ChooseFn }>({
  confirm: async () => false,
  choose: async () => "cancel",
});

/**
 * In-app replacement for window.confirm(), which does nothing inside the Tauri WebView.
 * Usage: `if (await confirm({ title, destructive: true })) { ... }`
 */
export const useConfirm = () => useContext(Ctx).confirm;

/** Like `confirm`, with a second option: `await choose({ …, secondaryLabel })` → "confirm" | "secondary" | "cancel". */
export const useChoice = () => useContext(Ctx).choose;

export function ConfirmProvider({ children }: { children: ReactNode }) {
  const [open, setOpen] = useState(false);
  // Kept after closing so the text doesn't vanish during the exit animation.
  const [opts, setOpts] = useState<ConfirmOptions>({ title: "" });
  const resolver = useRef<((c: Choice) => void) | null>(null);

  const choose = useCallback<ChooseFn>((o) => {
    resolver.current?.("cancel");
    setOpts(o);
    setOpen(true);
    return new Promise<Choice>((resolve) => { resolver.current = resolve; });
  }, []);
  const confirm = useCallback<ConfirmFn>(async (o) => (await choose(o)) === "confirm", [choose]);
  const value = useMemo(() => ({ confirm, choose }), [confirm, choose]);

  const settle = (c: Choice) => {
    resolver.current?.(c);
    resolver.current = null;
    setOpen(false);
  };

  return (
    <Ctx.Provider value={value}>
      {children}
      <AlertDialog open={open} onOpenChange={(o) => !o && settle("cancel")}>
        <AlertDialogContent className="max-h-[92vh] overflow-y-auto">
          <AlertDialogHeader>
            <AlertDialogTitle>{opts.title}</AlertDialogTitle>
            <AlertDialogDescription className="whitespace-pre-line">
              {opts.description ?? t("confirm.irreversible")}
            </AlertDialogDescription>
          </AlertDialogHeader>
          {/* three long buttons do not fit in a row: stacked, the main one on top */}
          <AlertDialogFooter className={opts.secondaryLabel ? "sm:flex-col-reverse" : undefined}>
            <AlertDialogCancel onClick={() => settle("cancel")}>{t("common.cancel")}</AlertDialogCancel>
            {opts.secondaryLabel && (
              <Button variant="outline" onClick={() => settle("secondary")}>{opts.secondaryLabel}</Button>
            )}
            <AlertDialogAction variant={opts.destructive ? "destructive" : "default"} onClick={() => settle("confirm")}>
              {opts.confirmLabel ?? t("common.delete")}
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </Ctx.Provider>
  );
}
