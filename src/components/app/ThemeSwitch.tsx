import { Monitor, Moon, Sun } from "lucide-react";
import { toast } from "sonner";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { t } from "@/i18n/uk";
import { errorMessage } from "@/lib/api";
import { appTheme, useThemePref } from "@/lib/appTheme";
import { THEME_PREFS, type ThemePref } from "@/lib/theme";

const ICONS = { light: Sun, dark: Moon, system: Monitor };

/** «Світла / Темна / Як у системі»; applies at once. */
export default function ThemeSwitch() {
  const pref = useThemePref();
  return (
    <Tabs value={pref} onValueChange={(v) => appTheme.set(v as ThemePref).catch((e) => toast.error(errorMessage(e)))}>
      <TabsList aria-label={t("settings.theme.title")}>
        {THEME_PREFS.map((p) => {
          const Icon = ICONS[p];
          return (
            <TabsTrigger key={p} value={p} className="px-3">
              <Icon /> {t(`settings.theme.${p}`)}
            </TabsTrigger>
          );
        })}
      </TabsList>
    </Tabs>
  );
}
