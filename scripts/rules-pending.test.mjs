// Pending rule tests (RULES.md): listed and visible, not enforced yet. Each names who provides
// the real test; when it lands, RULES.md points at it and the todo here goes.
import { test } from "node:test";

test.todo("R-DESIGN-001: every HUD surface uses the main window's design system (provided by agent/hud-design-v2)");
test.todo("R-DESIGN-002: no overlay text below the minimum size, inventory price icons readable at game resolution (provided by agent/hud-design-v2)");
test.todo("R-INV-010: F2 on an equipped item in the 1.0.2 test build adds it to the equipped items again (root cause in the shell, not reproduced by the domain test; fix pending in agent/fix-summary-loading)");
