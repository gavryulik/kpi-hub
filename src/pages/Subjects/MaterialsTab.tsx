import {
  Archive, Code2, ExternalLink, File as FileIcon, FileImage, FileMusic, FilePlus, FileSpreadsheet, FileText, FileVideo,
  FileX, FolderOpen, Link2, MoreHorizontal, Pencil, Plus, Presentation, Search, Trash2, TriangleAlert,
  type LucideIcon,
} from "lucide-react";
import { useState } from "react";
import { toast } from "sonner";
import { useConfirm } from "@/components/app/ConfirmProvider";
import EmptyState from "@/components/app/EmptyState";
import { AddFilesDialog, LinkDialog, RenameDialog } from "@/components/app/MaterialDialogs";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuRadioGroup, DropdownMenuRadioItem,
  DropdownMenuSeparator, DropdownMenuSub, DropdownMenuSubContent, DropdownMenuSubTrigger, DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Input } from "@/components/ui/input";
import { t } from "@/i18n/uk";
import { api, errorMessage } from "@/lib/api";
import { formatDate } from "@/lib/date";
import {
  categoryLabel, extensionOf, formatBytes, groupMaterials, iconKindFor, linkHost, reportMessages, summaryText, type FileIconKind,
} from "@/lib/materials";
import { MATERIAL_CATEGORIES, type Material, type MaterialCategory } from "@/lib/types";
import { useLoad } from "@/lib/useLoad";
import { useReadOnly } from "@/lib/readOnly";
import { cn } from "@/lib/utils";

const ICONS: Record<FileIconKind, LucideIcon> = {
  document: FileText, slides: Presentation, image: FileImage, table: FileSpreadsheet, archive: Archive,
  video: FileVideo, audio: FileMusic, code: Code2, file: FileIcon,
};

function iconFor(m: Material): LucideIcon {
  if (m.kind === "link") return Link2;
  if (m.missing) return FileX;
  return ICONS[iconKindFor(extensionOf(m.storedName))];
}

/** «Матеріали»: files and links of the subject, grouped by category, with search. */
export default function MaterialsTab({ subjectId }: { subjectId: number }) {
  const confirm = useConfirm();
  const { data, reload } = useLoad(() => api.listMaterials(subjectId), [subjectId]);
  const [query, setQuery] = useState("");
  const [busy, setBusy] = useState(false);
  const [choosingGroup, setChoosingGroup] = useState(false);
  const [linkFor, setLinkFor] = useState<MaterialCategory | null>(null);
  const [renaming, setRenaming] = useState<Material | null>(null);
  const readOnly = useReadOnly();

  async function attempt(fn: () => Promise<unknown>) {
    try {
      await fn();
    } catch (e) {
      toast.error(errorMessage(e));
    }
  }

  /** System file dialog (several files) → copied into the app's data folder, all in Rust. */
  async function addFiles(category: MaterialCategory) {
    setBusy(true);
    try {
      const r = await api.pickAndAddMaterials(subjectId, category);
      if (r.cancelled) return;
      for (const m of reportMessages(r)) toast[m.kind](m.text);
      reload();
    } catch (e) {
      toast.error(errorMessage(e));
    } finally {
      setBusy(false);
    }
  }

  async function remove(m: Material) {
    const ok = await confirm({
      title: t("materials.deleteTitle", { name: m.title }),
      description: m.kind === "file" ? t("materials.deleteFileText") : undefined,
      destructive: true,
    });
    if (!ok) return;
    await attempt(async () => {
      await api.deleteMaterial(m.id);
      toast.success(t("common.deleted"));
      reload();
    });
  }

  if (!data) return null;
  const { items, summary } = data;
  const groups = groupMaterials(items, query);

  const addButtons = readOnly ? null : (
    <>
      <Button variant="outline" disabled={busy} onClick={() => setChoosingGroup(true)}>
        <FilePlus /> {busy ? t("materials.adding") : t("materials.addFile")}
      </Button>
      <Button variant="outline" disabled={busy} onClick={() => setLinkFor("other")}>
        <Link2 /> {t("materials.addLink")}
      </Button>
    </>
  );

  return (
    <div data-tour="materials-root" className="space-y-5">
      {items.length === 0 ? (
        <EmptyState
          icon={FolderOpen}
          title={t("materials.emptyTitle")}
          text={readOnly ? undefined : t("materials.emptyText")}
          action={addButtons && <div className="flex gap-2">{addButtons}</div>}
        />
      ) : (
        <>
          <div className="flex flex-wrap items-center gap-3">
            <div className="relative min-w-52 flex-1">
              <Search className="pointer-events-none absolute top-2.5 left-2.5 size-4 text-muted-foreground" />
              <Input
                className="pl-8" placeholder={t("materials.search")} aria-label={t("materials.search")}
                value={query} onChange={(e) => setQuery(e.target.value)}
              />
            </div>
            {addButtons}
          </div>
          <p className="text-[13px] text-muted-foreground">{summaryText(summary)}</p>

          {groups.length === 0 && (
            <p className="rounded-xl border border-dashed px-4 py-8 text-center text-sm text-muted-foreground">
              {t("materials.noResults", { query: query.trim() })}
            </p>
          )}

          {groups.map(({ category, items: list }) => (
            <section key={category}>
              <div className="mb-2 flex items-center justify-between">
                <h2 className="text-[13px] font-medium text-muted-foreground">
                  {categoryLabel(category)} <span className="ml-1 tabular-nums">{list.length}</span>
                </h2>
                {!readOnly && <DropdownMenu modal={false}>
                  <DropdownMenuTrigger asChild>
                    <Button variant="ghost" size="icon-xs" disabled={busy} aria-label={t("materials.addToGroup", { group: categoryLabel(category) })}>
                      <Plus />
                    </Button>
                  </DropdownMenuTrigger>
                  <DropdownMenuContent align="end" className="w-44">
                    <DropdownMenuItem onSelect={() => addFiles(category)}><FilePlus /> {t("materials.addFileEllipsis")}</DropdownMenuItem>
                    <DropdownMenuItem onSelect={() => setLinkFor(category)}><Link2 /> {t("materials.addLinkEllipsis")}</DropdownMenuItem>
                  </DropdownMenuContent>
                </DropdownMenu>}
              </div>
              <ul className="divide-y overflow-hidden rounded-xl border bg-card">
                {list.map((m) => (
                  <MaterialRow
                    key={m.id}
                    material={m}
                    onOpen={() => attempt(() => api.openMaterial(m.id))}
                    onReveal={() => attempt(() => api.revealMaterial(m.id))}
                    onRename={() => setRenaming(m)}
                    onCategory={(c) => attempt(async () => { await api.setMaterialCategory(m.id, c); reload(); })}
                    onDelete={() => remove(m)}
                  />
                ))}
              </ul>
            </section>
          ))}
        </>
      )}

      {choosingGroup && (
        <AddFilesDialog
          onClose={() => setChoosingGroup(false)}
          onPick={(category) => { setChoosingGroup(false); void addFiles(category); }}
        />
      )}
      {linkFor && (
        <LinkDialog subjectId={subjectId} category={linkFor} onClose={() => setLinkFor(null)} onSaved={() => { setLinkFor(null); reload(); }} />
      )}
      {renaming && (
        <RenameDialog material={renaming} onClose={() => setRenaming(null)} onSaved={() => { setRenaming(null); reload(); }} />
      )}
    </div>
  );
}

function MaterialRow({
  material: m, onOpen, onReveal, onRename, onCategory, onDelete,
}: {
  material: Material;
  onOpen: () => void;
  onReveal: () => void;
  onRename: () => void;
  onCategory: (c: MaterialCategory) => void;
  onDelete: () => void;
}) {
  const readOnly = useReadOnly();
  const Icon = iconFor(m);
  const ext = extensionOf(m.storedName).toUpperCase();
  const details =
    m.kind === "link"
      ? [linkHost(m.url ?? ""), formatDate(m.addedAt)]
      : [ext, m.size !== null ? formatBytes(m.size) : "", formatDate(m.addedAt)];

  return (
    <li className="flex items-center gap-3 px-3.5 py-2.5">
      <span className={cn("grid size-8 shrink-0 place-items-center rounded-lg bg-muted text-muted-foreground", m.missing && "bg-warning/12 text-warning")}>
        <Icon className="size-4" />
      </span>
      <div className="min-w-0 flex-1">
        <button
          type="button"
          onClick={onOpen}
          disabled={m.missing}
          className="block max-w-full truncate text-left text-[13.5px] font-medium outline-none hover:underline focus-visible:underline disabled:no-underline disabled:opacity-70"
        >
          {m.title}
        </button>
        <div className="flex flex-wrap items-center gap-x-2 text-xs text-muted-foreground">
          {details.filter(Boolean).join(" · ")}
          {m.missing && (
            <span
              title={t("materials.missingHint")}
              className="inline-flex items-center gap-1 rounded-md bg-warning/12 px-1.5 py-0.5 font-medium text-warning"
            >
              <TriangleAlert className="size-3" /> {t("materials.missing")}
            </span>
          )}
        </div>
      </div>
      <Button variant="ghost" size="sm" onClick={onOpen} disabled={m.missing}>
        <ExternalLink /> {t("materials.open")}
      </Button>
      {readOnly ? (
        m.kind === "file" && (
          <Button variant="ghost" size="icon-sm" disabled={m.missing} onClick={onReveal} aria-label={t("materials.reveal")} title={t("materials.reveal")} className="text-muted-foreground">
            <FolderOpen />
          </Button>
        )
      ) : <DropdownMenu modal={false}>
        <DropdownMenuTrigger asChild>
          <Button variant="ghost" size="icon-sm" aria-label={t("materials.actions")} className="text-muted-foreground">
            <MoreHorizontal />
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end" className="w-52">
          {m.kind === "file" && (
            <DropdownMenuItem disabled={m.missing} onSelect={onReveal}><FolderOpen /> {t("materials.reveal")}</DropdownMenuItem>
          )}
          <DropdownMenuItem onSelect={onRename}><Pencil /> {t("materials.rename")}</DropdownMenuItem>
          <DropdownMenuSub>
            <DropdownMenuSubTrigger>{t("materials.changeCategory")}</DropdownMenuSubTrigger>
            <DropdownMenuSubContent>
              <DropdownMenuRadioGroup value={m.category} onValueChange={(v) => v !== m.category && onCategory(v as MaterialCategory)}>
                {MATERIAL_CATEGORIES.map((c) => (
                  <DropdownMenuRadioItem key={c} value={c}>{categoryLabel(c)}</DropdownMenuRadioItem>
                ))}
              </DropdownMenuRadioGroup>
            </DropdownMenuSubContent>
          </DropdownMenuSub>
          <DropdownMenuSeparator />
          <DropdownMenuItem variant="destructive" onSelect={onDelete}><Trash2 /> {t("materials.delete")}</DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>}
    </li>
  );
}
