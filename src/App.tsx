import { useEffect, useState } from "react";
import { AnimatePresence, MotionConfig, motion } from "motion/react";
import { HashRouter, Navigate, Route, Routes, useLocation, useNavigate } from "react-router-dom";
import Sidebar from "./components/Sidebar";
import ElectivesHost from "./components/app/ElectivesHost";
import SemesterHost from "./components/app/SemesterHost";
import TourRunner from "./components/TourRunner";
import { toast } from "sonner";
import { t } from "./i18n/uk";
import { api, errorMessage } from "./lib/api";
import { isProfileEmpty } from "./lib/profile";
import { SubjectsProvider } from "./lib/subjects";
import { useScheduleAutoRefresh } from "./lib/useScheduleAutoRefresh";
import About from "./pages/About";
import Rating from "./pages/Rating";
import Schedule from "./pages/Schedule";
import Onboarding from "./pages/Onboarding";
import Settings from "./pages/Settings";
import SubjectPage from "./pages/Subjects/SubjectPage";
import SubjectsList from "./pages/Subjects/List";
import Today from "./pages/Today";
import Tasks from "./pages/Tasks";
import { LEGACY_ROUTES } from "./lib/tasks";

type Gate = "loading" | "onboarding" | "ready";

/** First run (empty profile) shows onboarding instead of the main layout. */
function Shell() {
  const [gate, setGate] = useState<Gate>("loading");
  const navigate = useNavigate();
  const location = useLocation();
  useScheduleAutoRefresh(gate === "ready");

  useEffect(() => {
    api.getProfile()
      .then((p) => setGate(isProfileEmpty(p) ? "onboarding" : "ready"))
      .catch((e) => { toast.error(errorMessage(e)); setGate("ready"); });
  }, []);

  // told once, after the restart a restore causes
  useEffect(() => {
    api.takeRestoreResult()
      .then((r) => {
        if (r === "restored") toast.success(t("backup.restored"));
        if (r === "failed") toast.error(t("backup.restoreFailed"));
      })
      .catch(() => {});
  }, []);

  if (gate === "loading") return null;
  if (gate === "onboarding") {
    return <Onboarding onDone={() => { setGate("ready"); navigate("/"); }} />;
  }
  return (
    <div className="flex h-screen bg-background">
      <Sidebar />
      <TourRunner />
      <ElectivesHost />
      <SemesterHost />
      <main className="flex-1 overflow-y-auto">
        <AnimatePresence mode="wait" initial={false}>
          <motion.div
            key={location.pathname}
            initial={{ opacity: 0, y: 4 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0 }}
            transition={{ duration: 0.15, ease: "easeOut" }}
            className="mx-auto max-w-4xl px-10 py-9"
          >
            <Routes location={location}>
              <Route path="/" element={<Today />} />
              <Route path="/schedule" element={<Schedule />} />
              <Route path="/tasks" element={<Tasks />} />
              {LEGACY_ROUTES.map((r) => <Route key={r.from} path={r.from} element={<Navigate to={r.to} replace />} />)}
              <Route path="/rating" element={<Rating />} />
              <Route path="/subjects" element={<SubjectsList />} />
              <Route path="/subjects/:id" element={<SubjectPage />} />
              <Route path="/settings" element={<Settings />} />
              <Route path="/about" element={<About />} />
            </Routes>
          </motion.div>
        </AnimatePresence>
      </main>
    </div>
  );
}

export default function App() {
  return (
    <MotionConfig reducedMotion="user">
      <SubjectsProvider>
        <HashRouter>
          <Shell />
        </HashRouter>
      </SubjectsProvider>
    </MotionConfig>
  );
}
