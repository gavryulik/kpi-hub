import { invoke } from "@tauri-apps/api/core";
import { t } from "../i18n/uk";
import { ScheduleError } from "./kpiApi";
import type { AddLinkResult, AddMaterialsReport, AffectedItem, AppInfo, Assignment, AssignmentInput, BackupStatus, BuiltPrompt, BulkWorksInput, DayPlan, DeadlineItem, Electives, ExamsFetch, ExamsView, GradeBand, Grading, GradingGroup, GradingSummary, GroupChangePreview, GroupInput, ImportPrefs, ImportReport, Kind, KpiGroup, ManualDeadline, ManualDeadlineInput, ManualLessonInput, Material, MaterialCategory, MaterialsList, MaterialsSummary, NotificationSettings, NowNext, Occurrence, OrphanAction, Problems, Profile, RestoreInfo, RsoCandidate, RsoChoice, RsoPreview, RsoTarget, ScheduleView, SearchHit, SearchPage, Status, Subject, SubjectInput, SemesterProposal, SemesterStart, SubjectStats, SyllabusParse, Term, TasksFilter, TasksOverview, TourState } from "./types";

/** Backend errors arrive as ready-to-show Ukrainian strings. */
export function errorMessage(e: unknown): string {
  if (typeof e === "string" && e) return e;
  if (e instanceof ScheduleError) return e.message; // already a Ukrainian, user-facing message
  return t("common.actionFailed");
}

export const api = {
  getAutostart: () => invoke<boolean>("get_autostart"),
  setAutostart: (enabled: boolean) => invoke<void>("set_autostart", { enabled }),

  getProfile: () => invoke<Profile>("get_profile"),
  setProfile: (profile: Profile) => invoke<void>("set_profile", { profile }),
  getNotificationSettings: () => invoke<NotificationSettings>("get_notification_settings"),
  setNotificationSettings: (settings: NotificationSettings) =>
    invoke<void>("set_notification_settings", { settings }),

  listSubjects: () => invoke<Subject[]>("list_subjects"),
  getSubject: (id: number) => invoke<Subject>("get_subject", { id }),
  createSubject: (input: SubjectInput) => invoke<Subject>("create_subject", { input }),
  updateSubject: (id: number, input: SubjectInput) => invoke<Subject>("update_subject", { id, input }),
  deleteSubject: (id: number) => invoke<void>("delete_subject", { id }),

  listAssignments: (subjectId: number | null) => invoke<Assignment[]>("list_assignments", { subjectId }),
  createAssignment: (input: AssignmentInput) => invoke<Assignment>("create_assignment", { input }),
  updateAssignment: (id: number, input: AssignmentInput) =>
    invoke<Assignment>("update_assignment", { id, input }),
  setAssignmentStatus: (id: number, status: Status) =>
    invoke<Assignment>("set_assignment_status", { id, status }),
  openSubmitUndo: (id: number) => invoke<void>("open_submit_undo", { id }),
  undoSubmit: (id: number) => invoke<void>("undo_submit", { id }),
  /** First free number for a new work of this kind in the subject (numbers count per kind). */
  nextWorkNumber: (subjectId: number, kind: string) => invoke<number>("next_work_number", { subjectId, kind }),
  deleteAssignment: (id: number) => invoke<void>("delete_assignment", { id }),

  listDeadlines: (subjectId: number | null, includeDone: boolean) =>
    invoke<DeadlineItem[]>("list_deadlines", { subjectId, includeDone }),
  createDeadline: (input: ManualDeadlineInput) => invoke<ManualDeadline>("create_deadline", { input }),
  updateDeadline: (id: number, input: ManualDeadlineInput) =>
    invoke<ManualDeadline>("update_deadline", { id, input }),
  setDeadlineDone: (id: number, done: boolean) => invoke<ManualDeadline>("set_deadline_done", { id, done }),
  deleteDeadline: (id: number) => invoke<void>("delete_deadline", { id }),

  saveGroups: (groups: KpiGroup[]) => invoke<number>("save_groups", { groups }),
  groupsCount: () => invoke<number>("groups_count"),
  searchGroups: (query: string) => invoke<KpiGroup[]>("search_groups", { query }),
  findGroup: (name: string) => invoke<KpiGroup | null>("find_group", { name }),
  /** `manual`: the user asked for this refresh — deleted subjects are restored (see import.rs). */
  saveSchedule: (groupId: number, groupName: string, raw: string, currentWeek: number | null, manual: boolean) =>
    invoke<ScheduleView>("save_schedule", { groupId, groupName, raw, currentWeek, manual }),
  /** Saves the .ics file through a dialog: the number of events, or null when cancelled. */
  exportCalendar: (options: { lessons: boolean; session: boolean; lessonReminder: number | null; until: string }) =>
    invoke<number | null>("export_calendar", { options }),
  groupChangePreview: (raw: string) => invoke<GroupChangePreview>("group_change_preview", { raw }),
  /** Changes the group in one transaction (with a backup first when old subjects are deleted). */
  changeGroup: (change: { groupId: number; groupName: string; raw: string; currentWeek: number | null; removeOld: boolean; profile: Profile }) =>
    invoke<ScheduleView>("change_group", { change }),
  getTourState: () => invoke<TourState>("get_tour_state"),
  setTourState: (state: TourState) => invoke<void>("set_tour_state", { state }),
  getSchedule: () => invoke<ScheduleView>("get_schedule"),
  saveExams: (fetch: ExamsFetch) => invoke<ExamsView>("save_exams", { fetch }),
  getExams: () => invoke<ExamsView>("get_exams"),
  getDayPlan: () => invoke<DayPlan>("get_day_plan"),
  getNowNext: () => invoke<NowNext>("get_now_next"),
  getOccurrences: (from: string, to: string) => invoke<Occurrence[]>("get_occurrences", { from, to }),
  setCurrentWeek: (week: 1 | 2) => invoke<void>("set_current_week", { week }),
  setLessonOverride: (lessonKey: string, room: string | null, url: string | null) =>
    invoke<void>("set_lesson_override", { lessonKey, room, url }),
  bindDiscipline: (discipline: string, subjectId: number | null) =>
    invoke<void>("bind_discipline", { discipline, subjectId }),
  createManualLessons: (input: ManualLessonInput, weeks: (1 | 2)[]) =>
    invoke<number[]>("create_manual_lessons", { input, weeks }),
  updateManualLesson: (id: number, input: ManualLessonInput) => invoke<void>("update_manual_lesson", { id, input }),
  deleteManualLesson: (id: number) => invoke<void>("delete_manual_lesson", { id }),
  importSubjects: () => invoke<ImportReport>("import_subjects"),
  getElectives: () => invoke<Electives>("get_electives"),
  decideElectives: (shown: string[], hidden: string[]) =>
    invoke<ImportReport | null>("decide_electives", { shown, hidden }),
  dismissElectives: () => invoke<void>("dismiss_electives"),
  setDisciplineHidden: (discipline: string, hidden: boolean) =>
    invoke<ImportReport | null>("set_discipline_hidden", { discipline, hidden }),
  disciplineWorks: (discipline: string) => invoke<number>("discipline_works", { discipline }),
  getImportPrefs: () => invoke<ImportPrefs>("get_import_prefs"),
  setImportPrefs: (prefs: ImportPrefs) => invoke<void>("set_import_prefs", { prefs }),

  getGrading: (subjectId: number) => invoke<Grading | null>("get_grading", { subjectId }),
  /**
   * Saves the rules; rejects with a Ukrainian message if they are invalid, returns warnings otherwise.
   * `orphans`: what to do with the works of removed / shrunk items (ask first via `gradingChanges`).
   * `replace`: the whole РСО is being swapped (syllabus import).
   */
  saveGrading: (subjectId: number, grading: Grading, orphans: OrphanAction | null = null, replace = false) =>
    invoke<Problems>("save_grading", { subjectId, grading, orphans, replace }),
  /** «ПР 1–5»: works plus a one-work РСО item for each, all or nothing. */
  createWorksBulk: (input: BulkWorksInput) => invoke<number>("create_works_bulk", { input }),
  getTheme: () => invoke<string>("get_theme"),
  setTheme: (pref: string) => invoke<void>("set_theme", { pref }),
  /** Works that saving these rules would leave without an item. */
  gradingChanges: (subjectId: number, grading: Grading) =>
    invoke<AffectedItem[]>("grading_changes", { subjectId, grading }),
  clearGrading: (subjectId: number, orphans: OrphanAction | null) => invoke<void>("clear_grading", { subjectId, orphans }),
  /** With `subjectId` of a merged subject the sum is checked against its part's maximum. */
  checkGrading: (grading: Grading, subjectId: number | null = null) => invoke<Problems>("check_grading", { grading, subjectId }),
  /** Where a work without an explicit link would count. */
  /** Rejects more than the work's element gives. */
  setAssignmentPoints: (id: number, points: number) => invoke<void>("set_assignment_points", { id, points }),
  /** How many works «Створити відсутні роботи» would make. */
  missingWorks: (subjectId: number) => invoke<number>("missing_works", { subjectId }),
  createMissingWorks: (subjectId: number) => invoke<number>("create_missing_works", { subjectId }),
  matchRsoItem: (subjectId: number, kind: Kind, number: number | null, assignmentId: number | null) =>
    invoke<{ itemId: string; extra: boolean } | null>("match_rso_item", { subjectId, kind, number, assignmentId }),
  getGradingGroup: (subjectId: number) => invoke<GradingGroup | null>("get_grading_group", { subjectId }),
  /** Joins two subjects, or changes the settings of their pair. */
  saveGradingGroup: (input: GroupInput) => invoke<void>("save_grading_group", { input }),
  dissolveGradingGroup: (subjectId: number) => invoke<void>("dissolve_grading_group", { subjectId }),
  defaultGradingScale: () => invoke<GradeBand[]>("default_grading_scale"),
  // Materials: the system file dialog and all file work happen in Rust — the page only handles ids.
  listMaterials: (subjectId: number) => invoke<MaterialsList>("list_materials", { subjectId }),
  materialsSummary: (subjectId: number) => invoke<MaterialsSummary>("materials_summary", { subjectId }),
  /** Opens the file dialog (several files may be chosen) and copies the chosen files in. */
  pickAndAddMaterials: (subjectId: number, category: MaterialCategory) =>
    invoke<AddMaterialsReport>("pick_and_add_materials", { subjectId, category }),
  addMaterialLink: (subjectId: number, title: string, category: MaterialCategory, url: string) =>
    invoke<AddLinkResult>("add_link", { subjectId, title, category, url }),
  renameMaterial: (id: number, title: string) => invoke<Material>("rename_material", { id, title }),
  setMaterialCategory: (id: number, category: MaterialCategory) =>
    invoke<Material>("set_material_category", { id, category }),
  deleteMaterial: (id: number) => invoke<void>("delete_material", { id }),
  openMaterial: (id: number) => invoke<void>("open_material", { id }),
  exportRso: (subjectId: number) => invoke<{ title: string; code: string; json: string }>("share_export", { subjectId }),
  /** False when the dialog was cancelled. */
  saveRsoFile: (subjectId: number) => invoke<boolean>("share_save_file", { subjectId }),
  pickRsoFile: () => invoke<{ text: string; preview: RsoPreview } | null>("share_pick_file"),
  parseRso: (text: string) => invoke<RsoPreview>("share_parse", { text }),
  rsoImportChanges: (text: string, target: RsoTarget) => invoke<AffectedItem[]>("share_changes", { text, target }),
  applyRso: (text: string, target: RsoTarget, orphans: OrphanAction | null) =>
    invoke<number>("share_apply", { text, target, orphans }),
  currentTerm: () => invoke<Term>("current_term"),
  archiveTerms: () => invoke<Term[]>("archive_terms"),
  /** `term` null: the current one. Pairs go as a whole; returns the ids moved. */
  archiveSubjects: (ids: number[], term: { year: number; half: number } | null) => invoke<number[]>("archive_subjects", { ids, term }),
  restoreSubject: (id: number) => invoke<number[]>("restore_subject", { id }),
  /** `auto`: null when the window should not open by itself. */
  semesterProposal: (auto: boolean) => invoke<SemesterProposal | null>("semester_proposal", { auto }),
  startSemester: (input: SemesterStart) => invoke<{ archived: number; fresh: number; term: Term | null }>("start_semester", { input }),
  declineSemester: () => invoke<void>("decline_semester"),
  rsoShareCandidates: () => invoke<RsoCandidate[]>("share_candidates"),
  exportRsoMany: (subjectIds: number[]) => invoke<{ title: string; code: string; json: string }>("share_export_many", { subjectIds }),
  /** False when the dialog was cancelled. */
  saveRsoManyFile: (subjectIds: number[], fileName: string) => invoke<boolean>("share_save_many_file", { subjectIds, fileName }),
  rsoBundleMatches: (text: string) => invoke<(number | null)[]>("share_bundle_matches", { text }),
  rsoBundleChanges: (text: string, choices: RsoChoice[]) => invoke<AffectedItem[]>("share_bundle_changes", { text, choices }),
  applyRsoBundle: (text: string, choices: RsoChoice[], orphans: OrphanAction | null) =>
    invoke<number>("share_bundle_apply", { text, choices, orphans }),
  search: (query: string, pages: SearchPage[]) => invoke<SearchHit[]>("search", { query, pages }),
  listTasks: (filter: TasksFilter) => invoke<TasksOverview>("list_tasks", { filter }),
  appInfo: () => invoke<AppInfo>("app_info"),
  backupStatus: () => invoke<BackupStatus>("backup_status"),
  /** Asks where to save; null when cancelled. */
  createBackup: () => invoke<string | null>("create_backup"),
  /** Asks for a zip and checks it; nothing changes yet. */
  pickRestore: () => invoke<RestoreInfo | null>("pick_restore"),
  cancelRestore: () => invoke<void>("cancel_restore"),
  /** Replaces the data and restarts the app. */
  applyRestore: () => invoke<void>("apply_restore"),
  takeRestoreResult: () => invoke<"restored" | "failed" | null>("take_restore_result"),
  getDataDir: () => invoke<string>("get_data_dir"),
  revealDataDir: () => invoke<void>("reveal_data_dir"),
  revealMaterial: (id: number) => invoke<void>("reveal_material", { id }),
  listSubjectStats: () => invoke<SubjectStats[]>("list_subject_stats"),
  /** Turns an AI reply into a РСО (or readable errors). Nothing is saved. */
  parseSyllabusResponse: (raw: string) => invoke<SyllabusParse>("parse_syllabus_response", { raw }),
  buildSyllabusPrompt: (text: string) => invoke<BuiltPrompt>("build_syllabus_prompt", { text }),
  getPromptTemplate: (name: string) => invoke<string>("get_prompt_template", { name }),
  setPromptTemplate: (name: string, text: string) => invoke<void>("set_prompt_template", { name, text }),
  resetPromptTemplate: (name: string) => invoke<void>("reset_prompt_template", { name }),
  getGradingSummary: (subjectId: number) => invoke<GradingSummary | null>("get_grading_summary", { subjectId }),
};
