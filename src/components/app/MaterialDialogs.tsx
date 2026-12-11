import { useState } from "react";
import { toast } from "sonner";
import FormDialog from "@/components/app/FormDialog";
import FormField from "@/components/app/FormField";
import { Input } from "@/components/ui/input";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { t } from "@/i18n/uk";
import { api, errorMessage } from "@/lib/api";
import { categoryLabel, duplicateMessage, readLastCategory, saveLastCategory } from "@/lib/materials";
import { MATERIAL_CATEGORIES, type Material, type MaterialCategory } from "@/lib/types";

/** New link: address (required), name (optional — the host is used), group. */
export function LinkDialog({
  subjectId, category, onClose, onSaved,
}: { subjectId: number; category: MaterialCategory; onClose: () => void; onSaved: () => void }) {
  const [url, setUrl] = useState("");
  const [title, setTitle] = useState("");
  const [cat, setCat] = useState<MaterialCategory>(category);
  const [busy, setBusy] = useState(false);

  async function submit() {
    setBusy(true);
    try {
      const r = await api.addMaterialLink(subjectId, title.trim(), cat, url.trim());
      if (r.duplicate) toast.warning(duplicateMessage(r.material));
      else toast.success(t("common.saved"));
      onSaved();
    } catch (e) {
      toast.error(errorMessage(e));
      setBusy(false);
    }
  }

  return (
    <FormDialog title={t("materials.linkTitle")} onClose={onClose} onSubmit={submit} busy={busy} canSubmit={url.trim() !== ""}>
      <FormField label={t("materials.linkUrl")} htmlFor="mat-url">
        <Input
          id="mat-url" autoFocus type="url" inputMode="url" placeholder={t("materials.linkUrlPlaceholder")}
          value={url} onChange={(e) => setUrl(e.target.value)}
        />
      </FormField>
      <FormField label={t("materials.linkName")} hint={t("materials.linkNameHint")} htmlFor="mat-title">
        <Input id="mat-title" value={title} onChange={(e) => setTitle(e.target.value)} />
      </FormField>
      <FormField label={t("materials.group")}>
        <Select value={cat} onValueChange={(v) => setCat(v as MaterialCategory)}>
          <SelectTrigger className="w-full"><SelectValue /></SelectTrigger>
          <SelectContent>
            {MATERIAL_CATEGORIES.map((c) => <SelectItem key={c} value={c}>{categoryLabel(c)}</SelectItem>)}
          </SelectContent>
        </Select>
      </FormField>
    </FormDialog>
  );
}

/** Asks for the group first; only then does the caller open the system file dialog. */
export function AddFilesDialog({ onClose, onPick }: { onClose: () => void; onPick: (category: MaterialCategory) => void }) {
  const [cat, setCat] = useState<MaterialCategory>(readLastCategory);

  function submit() {
    saveLastCategory(cat);
    onPick(cat);
  }

  return (
    <FormDialog
      title={t("materials.addFilesTitle")}
      description={t("materials.addFilesHint")}
      onClose={onClose} onSubmit={submit} submitLabel={t("materials.pickFiles")}
    >
      <FormField label={t("materials.group")}>
        <Select value={cat} onValueChange={(v) => setCat(v as MaterialCategory)}>
          <SelectTrigger className="w-full" autoFocus><SelectValue /></SelectTrigger>
          <SelectContent>
            {MATERIAL_CATEGORIES.map((c) => <SelectItem key={c} value={c}>{categoryLabel(c)}</SelectItem>)}
          </SelectContent>
        </Select>
      </FormField>
    </FormDialog>
  );
}

/** Changes the name shown in the app; the file on disk keeps its own name. */
export function RenameDialog({
  material, onClose, onSaved,
}: { material: Material; onClose: () => void; onSaved: () => void }) {
  const [title, setTitle] = useState(material.title);
  const [busy, setBusy] = useState(false);

  async function submit() {
    setBusy(true);
    try {
      await api.renameMaterial(material.id, title.trim());
      toast.success(t("materials.renamed"));
      onSaved();
    } catch (e) {
      toast.error(errorMessage(e));
      setBusy(false);
    }
  }

  return (
    <FormDialog
      title={t("materials.renameTitle")}
      description={material.kind === "file" ? t("materials.renameHint") : undefined}
      onClose={onClose} onSubmit={submit} busy={busy} canSubmit={title.trim() !== ""}
    >
      <FormField label={t("materials.linkName")} htmlFor="mat-rename">
        <Input id="mat-rename" autoFocus value={title} onChange={(e) => setTitle(e.target.value)} />
      </FormField>
    </FormDialog>
  );
}
