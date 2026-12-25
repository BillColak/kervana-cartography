import { type Page, expect, test } from "@playwright/test";
import { mockTauri } from "./tauri-mock";

const card = (page: Page, label: string) => page.locator(".react-flow__node", { hasText: label });
const mode = (page: Page, name: string) =>
  page.getByRole("navigation", { name: "Mode" }).getByRole("button", { name }).click();
const pick = async (page: Page, label: string) => {
  await page.getByPlaceholder("Search niches...").fill(label);
  await page.getByRole("button", { name: label }).last().click();
};

test.beforeEach(async ({ page }) => {
  await page.addInitScript(mockTauri);
  await page.goto("/");
  await expect(page.locator(".react-flow__node")).toHaveCount(4);
});

test.describe("Explore", () => {
  test("shows the map with its connections", async ({ page }) => {
    await expect(page.locator(".react-flow__edge")).toHaveCount(3);
    await expect(page.getByText("AI: mock")).toBeVisible();
  });

  test("folds and unfolds a branch", async ({ page }) => {
    await card(page, "Fitness").getByLabel("Fold this branch").click();
    await expect(card(page, "Sleep")).toHaveCount(0);
    await expect(page.locator(".react-flow__edge")).toHaveCount(2);
    await card(page, "Fitness").getByLabel("Unfold 1 niches").click();
    await expect(card(page, "Sleep")).toBeVisible();
  });

  test("adds a niche under the selected one", async ({ page }) => {
    await card(page, "Sleep Optimization").click();
    await page.getByRole("button", { name: "Add niche" }).click();
    const dialog = page.getByRole("dialog");
    await dialog.getByRole("textbox").first().fill("Meal kits");
    await dialog
      .getByRole("button", { name: /add|create/i })
      .last()
      .click();
    await expect(card(page, "Meal kits")).toBeVisible();
    await expect(page.locator(".react-flow__edge")).toHaveCount(4);
  });

  test("deletes a branch after asking", async ({ page }) => {
    page.on("dialog", (d) => d.accept());
    await card(page, "Fitness").click({ button: "right" });
    await page.getByRole("menuitem", { name: /delete/i }).click();
    await expect(page.locator(".react-flow__node")).toHaveCount(2);
  });

  test("dark mode", async ({ page }) => {
    await page.getByLabel("Dark mode").click();
    await expect(page.locator("html")).toHaveClass(/dark/);
    await page.getByLabel("Light mode").click();
    await expect(page.locator("html")).not.toHaveClass(/dark/);
  });
});

test.describe("Notes", () => {
  test("opens with a double click and shows the details", async ({ page }) => {
    await card(page, "Fitness").dblclick();
    await expect(page.getByText("Expensive gym memberships")).toBeVisible();
    await expect(page.getByText("Adults 20-40")).toBeVisible();
    await expect(page.getByRole("heading", { name: "Fitness", exact: true })).toBeVisible();
  });

  test("keeps the last words when you switch niches at once", async ({ page }) => {
    await card(page, "Sleep").dblclick();
    await page.locator("[role=textbox][data-slate-editor]").click();
    await page.keyboard.type("# Naps");
    await pick(page, "Nutrition & Diet");
    await pick(page, "Sleep Optimization");
    await expect(page.getByRole("heading", { name: "Naps" })).toBeVisible();
  });

  test("says when a note could not be saved", async ({ page }) => {
    await card(page, "Sleep").dblclick();
    await page.evaluate(() => {
      // biome-ignore lint/suspicious/noExplicitAny: the mock put it there
      const tauri = (window as any).__TAURI_INTERNALS__;
      const { invoke } = tauri;
      tauri.invoke = (cmd: string, args: unknown) =>
        cmd === "update_node" ? Promise.reject("disk full") : invoke(cmd, args);
    });
    await page.locator("[role=textbox][data-slate-editor]").click();
    await page.keyboard.type("Naps");
    await expect(page.getByText(/Note not saved/)).toBeVisible();
  });

  test("opens a note the rich editor would damage as plain text", async ({ page }) => {
    await pick(page, "Nutrition & Diet");
    await page.getByRole("button", { name: "Note", exact: true }).click();
    const plain = page.getByLabel("Note as plain text");
    await expect(plain).toHaveValue(/<details>/);
    await plain.press("ControlOrMeta+End");
    await plain.pressSequentially(" Mine.");
    // At once, before the delayed save.
    await pick(page, "Sleep Optimization");
    await pick(page, "Nutrition & Diet");
    await expect(plain).toHaveValue("Fact.\n\n<details>Source</details> Mine.");
  });
});

test.describe("Evaluate", () => {
  test("asks for a profile once", async ({ page }) => {
    await mode(page, "Evaluate");
    await page.getByRole("button", { name: "Fill in your profile" }).click();
    await page.getByLabel("What can you build or do?").fill("Rust\n\nDesign");
    await page.getByRole("button", { name: "Save" }).click();
    await expect(page.getByRole("button", { name: "Fill in your profile" })).toHaveCount(0);
    await page.getByRole("button", { name: "Your profile" }).click();
    await expect(page.getByLabel("What can you build or do?")).toHaveValue("Rust\nDesign");
  });

  test("runs an analysis, follows an edit and ranks the niche first", async ({ page }) => {
    await pick(page, "Sleep Optimization");
    await mode(page, "Evaluate");
    await page.getByRole("button", { name: /Porter/ }).click();
    await page.getByRole("button", { name: "Run", exact: true }).click();
    await expect(page.getByText("An even fight.")).toBeVisible();
    await expect(page.getByLabel("Founder-market fit")).toContainText("50/100");

    await page.getByLabel("Rivalry", { exact: true }).fill("2");
    await page.keyboard.press("Enter");
    await expect(page.getByLabel("Founder-market fit")).toContainText("60/100");
    await expect(page.getByText("Edited by you")).toBeVisible();
    await expect(page.getByLabel("Founder-market fit")).toContainText("Too early to tell");

    await page.getByRole("button", { name: "All niches" }).click();
    await expect(page.getByRole("row").nth(1)).toContainText("Sleep Optimization");
  });

  test("says so when an analysis fails", async ({ page }) => {
    await pick(page, "Sleep Optimization");
    await mode(page, "Evaluate");
    await page.getByRole("button", { name: "Run", exact: true }).click();
    await expect(page.getByText(/could not be read/)).toBeVisible();
    await expect(page.getByRole("button", { name: "Run", exact: true })).toBeEnabled();
  });
});

test.describe("Execute", () => {
  test("drafts, accepts and flags later steps when an earlier one changes", async ({ page }) => {
    await pick(page, "Sleep Optimization");
    await mode(page, "Execute");
    const steps = page.getByRole("navigation", { name: "Steps" });

    for (const step of [1, 2]) {
      await page.getByRole("button", { name: "Draft with AI" }).click();
      await expect(page.locator("[role=textbox][data-slate-editor]")).toContainText(
        `Drafted text for step ${step}.`,
      );
      await page.getByRole("button", { name: "Accept and continue" }).click();
    }
    await expect(steps).toContainText("2 of 24 accepted");

    // A second draft is offered, not forced.
    await steps.getByRole("button").first().click();
    await page.locator("[role=textbox][data-slate-editor]").click();
    await page.keyboard.press("End");
    await page.keyboard.type(" Mine");
    await expect(steps.getByRole("button").nth(1)).toContainText("check");
    await page.getByRole("button", { name: "Draft with AI" }).click();
    await expect(page.locator("[role=textbox][data-slate-editor]")).toContainText("Mine");
    await page.getByRole("button", { name: "Replace mine" }).click();
    await expect(page.locator("[role=textbox][data-slate-editor]")).not.toContainText("Mine");

    await steps.getByRole("button").nth(1).click();
    await expect(page.getByText(/Step 1 changed after you accepted/)).toBeVisible();
    await page.getByRole("button", { name: "Accept again and continue" }).click();
    await expect(steps.getByText("check")).toHaveCount(0);

    // Editing a flagged step is not the same as accepting it again.
    await steps.getByRole("button").first().click();
    await page.getByLabel("What you already know").fill("New fact");
    await steps.getByRole("button").nth(1).click();
    await expect(page.getByText(/Step 1 changed after you accepted/)).toBeVisible();
    await page.getByLabel("What you already know").fill("Also new");
    await steps.getByRole("button").first().click();
    await expect(steps).toContainText("1 of 24 accepted");

    // What was typed just before "Add below mine" is kept.
    await page.getByRole("button", { name: "Draft with AI" }).click();
    await page.locator("[role=textbox][data-slate-editor]").last().click();
    await page.keyboard.press("ControlOrMeta+End");
    await page.keyboard.type(" Last words");
    await page.getByRole("button", { name: "Add below mine" }).click();
    await expect(page.locator("[role=textbox][data-slate-editor]")).toContainText("Last words");
  });
});
