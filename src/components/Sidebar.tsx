import { subjectFill } from "@/lib/color";
import { CalendarCheck, CalendarDays, Info, ListChecks, Plus, Search, Settings, Trophy, type LucideIcon } from "lucide-react";
import appIcon from "@/assets/app-icon.svg";
import { motion } from "motion/react";
import { useEffect, useState, type ReactNode } from "react";
import { NavLink, useNavigate } from "react-router-dom";
import { Button } from "@/components/ui/button";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { t } from "@/i18n/uk";
import { api } from "@/lib/api";
import ProfileDialog from "@/components/app/ProfileDialog";
import SearchDialog from "@/components/app/SearchDialog";
import { isSearchShortcut } from "@/lib/search";
import { profileChanged } from "@/lib/events";
import { useSubjects } from "@/lib/subjects";
import type { Profile } from "@/lib/types";
import SubjectForm from "@/pages/Subjects/SubjectForm";

function NavItem({
  to, end, icon: Icon, leading, label, trailing, tour,
}: { to: string; end?: boolean; tour?: string; icon?: LucideIcon; leading?: ReactNode; label: string; trailing?: ReactNode }) {
  return (
    <NavLink
      to={to}
      end={end}
      data-tour={tour}
      className={({ isActive }) =>
        `relative flex h-8 items-center gap-2.5 rounded-md px-2.5 text-[13px] outline-none transition-colors focus-visible:ring-2 focus-visible:ring-sidebar-ring ${
          isActive ? "font-medium text-sidebar-accent-foreground" : "text-sidebar-foreground/80 hover:text-sidebar-foreground"
        }`
      }
    >
      {({ isActive }) => (
        <>
          {isActive && (
            <motion.span
              layoutId="sidebar-active"
              className="absolute inset-0 rounded-md bg-sidebar-accent"
              transition={{ type: "spring", stiffness: 520, damping: 40 }}
            />
          )}
          <span className="relative flex size-4 items-center justify-center">
            {Icon ? <Icon className="size-4" strokeWidth={isActive ? 2.1 : 1.8} /> : leading}
          </span>
          <span className="relative flex-1 truncate">{label}</span>
          {trailing && <span className="relative">{trailing}</span>}
        </>
      )}
    </NavLink>
  );
}

export default function Sidebar() {
  const { subjects, openCounts, reload } = useSubjects();
  const navigate = useNavigate();
  const [creating, setCreating] = useState(false);
  const [profile, setProfile] = useState<Profile | null>(null);
  const [editingProfile, setEditingProfile] = useState(false);
  const [searching, setSearching] = useState(false);
  const mac = navigator.userAgent.includes("Mac");

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!isSearchShortcut(e)) return;
      e.preventDefault();
      // not over another window: leaving the page would drop what is being edited there
      if (!document.querySelector('[role="dialog"], [role="alertdialog"]')) setSearching(true);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  useEffect(() => {
    const load = () => api.getProfile().then(setProfile).catch(() => {});
    load();
    return profileChanged.on(load);
  }, []);

  return (
    <aside className="flex w-60 shrink-0 flex-col border-r bg-sidebar text-sidebar-foreground">
      <div className="flex items-center gap-2 px-4 pb-4 pt-5">
        <img src={appIcon} alt="" className="size-7 shrink-0 rounded-[6px] dark:ring-1 dark:ring-border" draggable={false} />
        <span className="text-sm font-semibold tracking-tight">{t("app.name")}</span>
      </div>

      <div className="px-2 pb-2">
        <button
          type="button" data-tour="search" onClick={() => setSearching(true)}
          className="flex h-8 w-full items-center gap-2.5 rounded-md border bg-background px-2.5 text-[13px] text-muted-foreground outline-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-sidebar-ring"
        >
          <Search className="size-4" />
          <span className="flex-1 text-left">{t("search.button")}</span>
          <span className="text-[11px]">{mac ? "⌘K" : "Ctrl K"}</span>
        </button>
      </div>

      <nav className="space-y-0.5 px-2">
        <NavItem to="/" end icon={CalendarCheck} label={t("nav.today")} tour="nav-today" />
        <NavItem to="/schedule" icon={CalendarDays} label={t("nav.schedule")} tour="nav-schedule" />
        <NavItem to="/tasks" icon={ListChecks} label={t("nav.tasks")} />
        <NavItem to="/rating" icon={Trophy} label={t("nav.rating")} tour="nav-rating" />
      </nav>

      <div data-tour="subjects" className="mt-6 flex items-center justify-between rounded-md pl-4 pr-2">
        <NavLink to="/subjects" end className="text-xs font-medium text-muted-foreground hover:text-sidebar-foreground">
          {t("nav.subjects")}
        </NavLink>
        <Tooltip>
          <TooltipTrigger asChild>
            <Button variant="ghost" size="icon-xs" aria-label={t("sidebar.newSubject")} onClick={() => setCreating(true)}>
              <Plus />
            </Button>
          </TooltipTrigger>
          <TooltipContent side="right">{t("sidebar.newSubject")}</TooltipContent>
        </Tooltip>
      </div>
      <nav className="mt-1 flex-1 space-y-0.5 overflow-y-auto px-2 pb-2">
        {subjects.map((s) => (
          <NavItem
            key={s.id}
            to={`/subjects/${s.id}`}
            leading={<span className="size-2.5 rounded-[3px]" style={{ background: subjectFill(s.color) }} />}
            label={s.shortName || s.name}
            trailing={
              openCounts[s.id] ? (
                <span className="text-[11px] tabular-nums text-muted-foreground">{openCounts[s.id]}</span>
              ) : undefined
            }
          />
        ))}
      </nav>

      <div className="border-t p-2">
        <NavItem to="/settings" icon={Settings} label={t("nav.settings")} tour="nav-settings" />
        <NavItem to="/about" icon={Info} label={t("nav.about")} />
        {profile && (profile.fullName || profile.group) && (
          <button
            type="button" data-tour="profile" onClick={() => setEditingProfile(true)} title={t("profile.edit")}
            className="mt-1 block w-full rounded-lg px-2.5 py-1.5 text-left outline-none hover:bg-sidebar-accent focus-visible:ring-3 focus-visible:ring-ring/50"
          >
            <div className="truncate text-[13px] font-medium">{profile.fullName}</div>
            <div className="truncate text-xs text-muted-foreground">{profile.group}</div>
          </button>
        )}
      </div>

      {creating && (
        <SubjectForm
          onClose={() => setCreating(false)}
          onSaved={(s) => { setCreating(false); reload(); navigate(`/subjects/${s.id}`); }}
        />
      )}
      {searching && <SearchDialog onClose={() => setSearching(false)} />}
      {editingProfile && profile && <ProfileDialog profile={profile} onClose={() => setEditingProfile(false)} />}
    </aside>
  );
}
