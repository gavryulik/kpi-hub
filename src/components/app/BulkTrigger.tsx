import { ListPlus } from "lucide-react";
import { motion } from "motion/react";
import { Button } from "@/components/ui/button";
import { formatCount, t } from "@/i18n/uk";
import { MAX_BULK, type ParsedRange } from "@/lib/bulk";

/** Under a name field: «Створити N елементів» for a range template, or why the range can not be used. */
export default function BulkTrigger({ range, onOpen }: { range: ParsedRange; onOpen: () => void }) {
  if (range.status === "none") return null;
  return (
    <motion.div initial={{ opacity: 0, y: -4 }} animate={{ opacity: 1, y: 0 }} transition={{ duration: 0.16 }}>
      {range.status === "ok" ? (
        <Button type="button" variant="secondary" size="sm" onClick={onOpen}>
          <ListPlus /> {t("bulk.open", { count: formatCount(range.numbers.length, "elements") })}
        </Button>
      ) : (
        <p className="text-xs text-warning">
          {t(range.status === "reversed" ? "bulk.reversed" : "bulk.tooMany", { max: MAX_BULK })}
        </p>
      )}
    </motion.div>
  );
}
