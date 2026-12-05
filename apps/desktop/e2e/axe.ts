// axe-core check shared by the v0.2.0 specs (same tags and bar as a11y.e2e.ts: zero serious/critical).
import AxeBuilder from "@axe-core/playwright";
import { expect, type Page } from "@playwright/test";

export async function expectAccessible(page: Page, name: string) {
  const { violations } = await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa", "best-practice"]).analyze();
  for (const v of violations) console.log(`[axe] ${name}: ${v.impact} ${v.id} (${v.nodes.length}×) ${v.help} — ${v.nodes[0]?.target.join(" ")}`);
  expect(violations.filter((v) => v.impact === "serious" || v.impact === "critical").map((v) => `${v.impact} ${v.id}`), name).toEqual([]);
}
