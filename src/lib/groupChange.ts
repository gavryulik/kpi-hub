import { formatCount, t } from "@/i18n/uk";
import type { GroupChangePreview } from "./types";

/** What the user chose in the group change dialog. */
export type GroupDecision = "remove" | "keep" | "cancel";

export interface GroupChangeDialog {
  title: string;
  description: string;
  confirmLabel: string;
  /** Only when there is something to delete: «Змінити групу, але залишити старі предмети». */
  secondaryLabel?: string;
}

/** The confirmation before a group change: what goes, what stays, three ways or two. */
export function groupChangeDialog(p: GroupChangePreview, group: string): GroupChangeDialog {
  const title = t("profile.changeGroupTitle", { group });
  if (p.subjects === 0) {
    const lines = [t("profile.changeGroupHint", { group }), t("profile.changeGroupReset")];
    return { title, description: lines.join("\n\n"), confirmLabel: t("profile.changeGroupConfirm") };
  }
  const lines = [
    t("profile.changeGroupOld", { group, names: p.names.join(", ") }),
    t("profile.changeGroupWillDelete", {
      subjects: formatCount(p.subjects, "subjectsCount"),
      works: formatCount(p.works, "worksAcc"),
      materials: formatCount(p.materials, "materials"),
    }),
  ];
  if (p.kept > 0) lines.push(t("profile.changeGroupKept", { kept: formatCount(p.kept, "subjectsCount") }));
  if (p.manual > 0) lines.push(t("profile.changeGroupManual", { manual: formatCount(p.manual, "subjectsCount") }));
  lines.push(t("profile.changeGroupBackup"), t("profile.changeGroupReset"));
  return {
    title,
    description: lines.join("\n\n"),
    confirmLabel: t("profile.changeGroupRemove"),
    secondaryLabel: t("profile.changeGroupKeep"),
  };
}

/** The dialog's answer as a decision; with nothing to delete «confirm» only changes the group. */
export function groupDecision(choice: "confirm" | "secondary" | "cancel", p: GroupChangePreview): GroupDecision {
  if (choice === "cancel") return "cancel";
  return choice === "confirm" && p.subjects > 0 ? "remove" : "keep";
}
