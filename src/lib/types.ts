export type Kind = "lab" | "practical" | "coursework" | "rgr" | "test" | "exam" | "bonus" | "other";
/** A checked РСО package: one subject, or the two parts of a combined grading. */
export interface RsoPackage {
  title: string;
  controlType: ControlType;
  admissionThreshold: number | null;
  scale: GradeBand[];
  bonusCap: number;
  creditWork: boolean;
  parts: { title: string; maxPoints: number; items: GradingItem[] }[];
  /** «Річний предмет» (format version 3). */
  yearly: boolean;
}

export interface RsoPreview {
  package: RsoPackage | null;
  /** A set of several subjects (format version 2); `package` is null then. */
  entries: RsoEntry[];
  errors: string[];
  warnings: string[];
}

/** One subject of a set: `package` only when it has no errors. */
export interface RsoEntry {
  title: string;
  package: RsoPackage | null;
  errors: string[];
  warnings: string[];
}

/** A subject with rules, for «Кілька предметів». */
export interface RsoCandidate {
  subjectId: number;
  name: string;
  /** incomplete: the elements do not add up yet; combined: shared on its own only. */
  state: "ready" | "incomplete" | "combined" | "yearly";
}

/** Where one entry of a set goes. */
export interface RsoChoice {
  index: number;
  subjectId: number;
}

export interface RsoTarget {
  subjectId: number;
  partnerId: number | null;
  /** Which part (0 or 1) the current subject is. */
  position: number;
}

export type SearchGroup = "subject" | "work" | "deadline" | "material" | "exam" | "page";

export interface SearchHit {
  group: SearchGroup;
  id: number;
  subjectId: number | null;
  title: string;
  /** Work kind, or `file` / `link` of a material. */
  kind: string | null;
  number: number | null;
  status: string | null;
  /** Exam start or deadline. */
  date: string | null;
  /** Route of an app page. */
  path: string | null;
  /** The subject (of a work, a material, a deadline) is in «Архів». */
  archived: boolean;
}

export interface SearchPage {
  path: string;
  title: string;
}

export type TasksMode = "all" | "week" | "dated" | "undated";
export type TasksView = "subjects" | "date";

export interface TasksFilter {
  mode: TasksMode;
  view: TasksView;
  subjectId: number | null;
  /** false: active (default); true: only the handed in works and ticked deadlines. */
  finished: boolean;
}

export type Task = ({ source: "work" } & Assignment) | ({ source: "manual" } & ManualDeadline);

export interface TasksOverview {
  view: TasksView;
  /** `subjectId` null: «Власні», or the single list of the date view. */
  groups: { subjectId: number | null; tasks: Task[] }[];
  /** Works and manual deadlines in the whole app, whatever the filter. */
  total: number;
}

export interface AppInfo {
  version: string;
  os: string;
  arch: string;
}

export interface BackupStatus {
  /** About how big a copy will be. */
  size: number;
  lastBackupAt: string | null;
}

/** A checked copy that is waiting to replace the data. */
export interface RestoreInfo {
  createdAt: string;
  subjects: number;
  files: number;
  bytes: number;
}

export type Status = "todo" | "in_progress" | "done" | "submitted";
export const KINDS: Kind[] = ["lab", "practical", "coursework", "rgr", "test", "exam", "bonus", "other"];
/** In order: a work only moves forward, «Здано» is final (Rust enforces it). */
export const STATUSES: Status[] = ["todo", "in_progress", "done", "submitted"];

export interface Link {
  label: string;
  url: string;
}

export interface SubjectInput {
  name: string;
  shortName: string | null;
  teachers: string[];
  color: string;
  links: Link[];
}
export type TeacherRole = "lec" | "prac" | "lab";

export interface Subject extends SubjectInput {
  id: number;
  /** Teacher name → what they teach; filled from the schedule. */
  teacherRoles: Record<string, TeacherRole[]>;
  grading: unknown | null;
  createdAt: string;
  /** Set when the subject is in «Архів»: the id of its term. */
  archivedTerm: number | null;
}

/** A subject in the «Новий семестр» window. */
export interface SemesterRow {
  id: number;
  name: string;
  works: number;
  hasRso: boolean;
  /** «Річний предмет»: never offered for the archive. */
  yearly: boolean;
  /** In a combined grading: continues as it is. */
  combined: boolean;
}

export interface SemesterProposal {
  /** Opened by itself after a schedule refresh (false: «Почати новий семестр»). */
  auto: boolean;
  /** The semester that ends: archived subjects get its label. */
  closing: Term;
  options: Term[];
  /** Bound to disciplines none of which is in the schedule now. */
  gone: SemesterRow[];
  continuing: SemesterRow[];
  /** Not bound to the schedule (own subjects): offered in the manual window only. */
  other: SemesterRow[];
  sessionOngoing: boolean;
  lastExam: string | null;
}

export interface TermKey {
  year: number;
  half: number;
}

export interface SemesterStart {
  closing: TermKey;
  archive: number[];
  /** «Почати з чистого аркуша» for continuing subjects. */
  fresh: { subjectId: number; copyRso: boolean }[];
}

/** A semester: `year` is the year the academic year starts in (2026 for 2026/27). */
export interface Term {
  id: number | null;
  year: number;
  half: 1 | 2;
  /** «1 семестр 2026/27». */
  label: string;
}

export interface AssignmentInput {
  subjectId: number;
  kind: Kind;
  number: number | null;
  title: string;
  description: string;
  deadlineAt: string | null;
  status: Status;
  points: number | null;
  /** Grading item this work counts for; null = matched automatically by kind and number. */
  rsoItem: string | null;
  /** Taken out of the grading on purpose: counts for nothing, never matched automatically. */
  rsoDetached: boolean;
}
export interface Assignment extends AssignmentInput {
  id: number;
  createdAt: string;
  updatedAt: string;
}

export interface ManualDeadlineInput {
  subjectId: number | null;
  title: string;
  dueAt: string;
}
export interface ManualDeadline extends ManualDeadlineInput {
  id: number;
  done: boolean;
  createdAt: string;
}

export interface DeadlineItem {
  source: "assignment" | "manual";
  id: number;
  subjectId: number | null;
  title: string;
  kind: Kind | null;
  number: number | null;
  dueAt: string;
  done: boolean;
}

export interface Profile {
  fullName: string;
  group: string;
  /** KPI schedule API id, set when the group is picked from the list. */
  groupId: number | null;
}

export interface NotificationSettings {
  enabled: boolean;
  offsetsMin: number[];
  lessonsEnabled: boolean;
  lessonOffsetMin: number;
}

// ---- Schedule (stage 2) ----
export type LessonKind = "lec" | "prac" | "lab" | "other";
export const LESSON_KINDS: LessonKind[] = ["lec", "prac", "lab", "other"];

export interface KpiGroup {
  id: number;
  name: string;
  faculty: string;
}

export interface Lesson {
  id: number;
  source: "kpi" | "manual";
  week: 1 | 2;
  /** 1 = Monday */
  day: number;
  /** "HH:MM", Europe/Kyiv */
  start: string;
  name: string;
  kind: LessonKind;
  lecturer: string | null;
  location: string | null;
  dates: string[];
  lessonKey: string;
  room: string | null;
  url: string | null;
  subjectId: number | null;
}

export interface Occurrence {
  lesson: Lesson;
  date: string;
  startsAt: string;
  endsAt: string;
}

export interface ElectiveSlot {
  week: 1 | 2;
  day: number;
  start: string;
}

/** A discipline that shares a slot with another one (see `electives.rs`). */
export interface Elective {
  name: string;
  slots: ElectiveSlot[];
  checked: boolean;
}

export interface Electives {
  pending: Elective[];
  all: Elective[];
  hidden: string[];
  /** Open the window by itself: a new group's schedule has just arrived. */
  ask: boolean;
}

export interface ScheduleMeta {
  groupId: number | null;
  groupName: string | null;
  fetchedAt: string | null;
  week1Monday: string | null;
}

/** What a group change would delete (`group_change_preview`). */
export interface GroupChangePreview {
  /** Subjects of the old schedule without a counterpart in the new one. */
  subjects: number;
  works: number;
  materials: number;
  names: string[];
  /** Subjects of the old schedule that are in the new one too. */
  kept: number;
  /** Subjects the user made: never deleted. */
  manual: number;
}

export interface ImportReport {
  created: number;
  linked: number;
  updated: number;
  skippedIgnored: number;
}

export interface ImportPrefs {
  autoCreate: boolean;
}

export interface ScheduleView {
  meta: ScheduleMeta;
  lessons: Lesson[];
  /** Downloaded KPI classes, hidden ones included. */
  kpiLessons: number;
  currentWeek: 1 | 2 | null;
  currentMonday: string;
  /** Present when subjects were auto-created together with this schedule save. */
  import?: ImportReport;
}

export interface NowNext {
  current: Occurrence | null;
  next: Occurrence | null;
  today: Occurrence[];
}

export interface UpcomingDay {
  /** Kyiv date, "YYYY-MM-DD". */
  date: string;
  /** 1 = tomorrow. */
  daysAhead: number;
  /** All classes of the day by start time; the first is the nearest. */
  items: Occurrence[];
}

/** What «Сьогодні» shows for classes: what is left today, or else the nearest day with classes. */
export interface DayPlan {
  card: Occurrence | null;
  ongoing: boolean;
  /** Other classes still ahead today (finished ones are not included). */
  rest: Occurrence[];
  /** Only when nothing is left today. */
  day: UpcomingDay | null;
}

export interface ManualLessonInput {
  day: number;
  start: string;
  name: string;
  kind: LessonKind;
  lecturer: string | null;
}

// ---- Grading (РСО), stage 5 ----
export type GradingKind = "lab" | "practical" | "coursework" | "rgr" | "test" | "exam" | "bonus" | "other";
export const GRADING_KINDS: GradingKind[] = ["lab", "practical", "coursework", "rgr", "test", "exam", "bonus", "other"];

/** A bonus is either part of the 100 points («inside», the default) or extra points on top («over»). */
export type BonusMode = "inside" | "over";

export interface GradingItem {
  id: string;
  name: string;
  kind: GradingKind;
  count: number;
  /** Maximum for ONE work; the item is worth count × maxPoints. */
  maxPoints: number;
  /** Matters for a bonus only. */
  bonusMode: BonusMode;
  /** «Річний предмет» only: the semester of the element. */
  semester?: 1 | 2 | null;
}

export interface GradeBand {
  grade: string;
  min: number;
}

export type ControlType = "exam" | "credit";

export interface Grading {
  /** Missing in rules saved earlier = exam. */
  controlType: ControlType;
  items: GradingItem[];
  /** null = automatic (60% of the semester points). */
  admissionThreshold: number | null;
  scale: GradeBand[];
  source: "manual" | "syllabus";
  /** «Річний предмет»: elements of two semesters, one grade at the end of the year. */
  yearly?: boolean;
}

export interface Problems {
  /** Works made by the save. */
  createdWorks: number;
  errors: string[];
  warnings: string[];
}

export interface GradingSlot {
  assignmentId: number | null;
  kind: string | null;
  number: number | null;
  title: string | null;
  status: Status | null;
  points: number | null;
  closed: boolean;
  extra: boolean;
}

export interface GradingItemSummary {
  id: string;
  name: string;
  kind: GradingKind;
  bonusMode: BonusMode;
  firstNumber: number;
  count: number;
  maxPoints: number;
  totalMax: number;
  earned: number;
  graded: number;
  remainingMax: number;
  slots: GradingSlot[];
  semester: 1 | 2 | null;
}

/** One semester of a yearly subject. */
export interface YearPart {
  half: 1 | 2;
  earned: number;
  max: number;
  remainingMax: number;
}

export type AdmissionStatus = "admitted" | "possible" | "impossible";

/** What the standing means for the form of control. */
export type Verdict =
  /** Credit */
  | "credited" | "not_credited"
  /** Exam; `no_admission` = a combined grading without one. */
  | "admitted_to_exam" | "possible" | "not_admitted" | "no_admission";

export interface GradingTarget {
  grade: string;
  min: number;
  needed: number;
  achieved: boolean;
  reachable: boolean;
}

export interface GradingSummary {
  controlType: ControlType;
  verdict: Verdict;
  items: GradingItemSummary[];
  unassigned: number[];
  earned: number;
  grade: GradeBand | null;
  semester: { earned: number; max: number; remainingMax: number };
  /** Exams only (and null for a combined one without admission). */
  admission: {
    threshold: number;
    thresholdIsDefault: boolean;
    semesterEarned: number;
    toGo: number;
    maxReachable: number;
    status: AdmissionStatus;
  } | null;
  /** Set when the subject is part of a combined grading. */
  group: GroupSummary | null;
  /** «Річний предмет»: the two semesters apart; the totals above are the year's. */
  year: { current: 1 | 2; parts: YearPart[] } | null;
  forecast: {
    /** «Ще можна отримати»: what can still be added within the 100, without a bonus on top. */
    remainingMax: number;
    /** What is left of the bonuses on top of the 100: shown apart as «+15 бонус». */
    bonusLeft: number;
    maxPossible: number;
    /** Credit only: what is left to «Зараховано» (60 points). */
    credit: { min: number; needed: number; achieved: boolean; reachable: boolean } | null;
    targets: GradingTarget[];
  };
}

export interface RsoBrief {
  controlType: ControlType;
  verdict: Verdict;
  /** Points left to a credit (0 for an exam or once credited). */
  toCredit: number;
  earned: number;
  maxPossible: number;
  grade: string | null;
  admission: AdmissionStatus | null;
  threshold: number;
  toGo: number;
  /** «Річний предмет»: the semester that goes on now. */
  yearPart: YearPart | null;
}

// ---- Combined grading («Об'єднане оцінювання») ----
export interface GroupInput {
  name: string;
  controlType: ControlType;
  /** null = «Допуск не передбачено». */
  admissionThreshold: number | null;
  bonusCap: number;
  /** Below 60 a credit test can be written (shown as a note). */
  creditWork: boolean;
  /** Part 1 first. */
  parts: { subjectId: number; maxPoints: number }[];
}
export interface GradingGroup extends GroupInput {
  id: number;
}

export interface PartSummary {
  subjectId: number;
  maxPoints: number;
  /** Ordinary points that count; below `raw` when cut at the maximum. */
  earned: number;
  raw: number;
  /** Sum of the maxima of the part's items. */
  described: number;
}

export interface GroupSummary {
  id: number;
  name: string;
  position: number;
  bonusCap: number;
  bonusEarned: number;
  bonusRaw: number;
  creditWork: boolean;
  parts: PartSummary[];
}

export interface GroupBrief {
  id: number;
  name: string;
  firstSubjectId: number;
  parts: number[];
  works: { done: number; total: number };
}

/** Per-subject numbers for cards and the «Рейтинг» screen. */
export interface SubjectStats {
  subjectId: number;
  works: { done: number; total: number };
  rso: RsoBrief | null;
  group: GroupBrief | null;
}

export interface SyllabusParse {
  grading: Grading | null;
  errors: string[];
  warnings: string[];
  /** No scale in the syllabus: the KPI one was filled in. */
  defaultScale: boolean;
  /** No admission threshold in the syllabus: 60% of the semester points will be used. */
  autoThreshold: boolean;
}

export interface BuiltPrompt {
  prompt: string;
  chars: number;
  tooLong: boolean;
}

export interface AffectedWork {
  id: number;
  kind: string;
  number: number | null;
  title: string;
  points: number | null;
}

/** An item whose works are touched by changing the rules: removed, or its count lowered. */
export interface AffectedItem {
  itemId: string;
  itemName: string;
  change: "removed" | "reduced";
  newCount: number | null;
  works: AffectedWork[];
}

export type OrphanAction = "delete" | "keep";

// ---- Materials ----
export type MaterialKind = "file" | "link";
export type MaterialCategory = "lecture" | "practice" | "lab" | "other";
/** Display order of the groups. */
export const MATERIAL_CATEGORIES: MaterialCategory[] = ["lecture", "practice", "lab", "other"];

export interface Material {
  id: number;
  subjectId: number;
  kind: MaterialKind;
  title: string;
  category: MaterialCategory;
  storedName: string | null;
  url: string | null;
  size: number | null;
  addedAt: string;
  /** A file whose copy is no longer in the data folder. */
  missing: boolean;
}

export interface MaterialsSummary {
  files: number;
  links: number;
  /** Bytes of all the subject's files. */
  totalSize: number;
}

export interface MaterialsList {
  items: Material[];
  summary: MaterialsSummary;
}

export interface AddMaterialsReport {
  /** The dialog was closed without choosing a file. */
  cancelled: boolean;
  added: Material[];
  /** Skipped: the subject already has a file with the same content (any category). */
  duplicates: { name: string; existing: Material }[];
  failed: { name: string; message: string }[];
}

export interface AddLinkResult {
  /** The same address is already in the subject; nothing was added and `material` is the existing one. */
  duplicate: boolean;
  material: Material;
}

// ---- Session schedule ----

export type ExamsState = "never" | "published" | "empty" | "failed";
export type ExamKind = "exam" | "credit" | "consultation" | "unknown";

export interface ExamsMeta {
  groupId: number | null;
  state: ExamsState;
  fetchedAt: string | null;
  publishedAt: string | null;
  /** Technical text of the last failed attempt. */
  error: string | null;
}

export interface Exam {
  id: number;
  source: "kpi";
  discipline: string;
  shortName: string | null;
  kind: ExamKind;
  startsAt: string | null;
  hasTime: boolean;
  dateRaw: string;
  room: string | null;
  lecturer: string | null;
  /** The API marked it «(N перескладання)». */
  retake: boolean;
  status: "active" | "cancelled";
  changedAt: string | null;
  /** Changed or cancelled within the last week. */
  changed: boolean;
  prevStartsAt: string | null;
  prevRoom: string | null;
  subjectId: number | null;
  /** Kyiv calendar days until the exam (0 = today, negative = past). */
  daysLeft: number | null;
  upcoming: boolean;
}

export interface ExamsReport {
  created: number;
  changed: number;
  cancelled: number;
  firstPublication: boolean;
}

export interface ExamsView {
  meta: ExamsMeta;
  exams: Exam[];
  nextId: number | null;
  report?: ExamsReport;
}

/** What the WebView got from the exams endpoint; Rust stores it and decides the state. */
export interface ExamsFetch {
  groupId: number;
  kind: "ok" | "not_found" | "failed";
  httpStatus: number | null;
  body: string | null;
  error: string | null;
}

export interface TourState {
  main: "pending" | "done" | null;
  pages: Partial<Record<"today" | "schedule" | "rating" | "subject" | "settings" | "tasks", boolean>>;
}

export type BulkWorksInput = {
  subjectId: number;
  kind: Kind;
  description: string;
  deadlineAt: string | null;
  status: Status;
  entries: { itemId: string; name: string; number: number | null; title: string; maxPoints: number }[];
};
