import { AnimatePresence, motion } from "motion/react";
import type { GradeLayer } from "@/lib/season";

/**
 * A season's layers over a picture, each fading in and out with its season (opacity only). They
 * blend with what lies under them in their stacking context: give the picture and this one of
 * their own (`isolate`).
 */
export function SeasonGrade({ layers = [] }: { layers?: GradeLayer[] }) {
  return (
    <AnimatePresence initial={false}>
      {layers.map(({ blend, background, opacity = 1 }) => (
        <motion.div
          key={`${blend} ${background}`}
          aria-hidden
          className="pointer-events-none absolute inset-0"
          style={{ background, mixBlendMode: blend }}
          initial={{ opacity: 0 }}
          animate={{ opacity }}
          exit={{ opacity: 0 }}
          transition={{ duration: 0.45 }}
        />
      ))}
    </AnimatePresence>
  );
}
