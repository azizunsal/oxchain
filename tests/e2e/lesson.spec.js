const { test, expect } = require('@playwright/test');

test('completes the guided lesson and comprehension check', async ({ page }) => {
  await page.goto('/lesson');
  await expect(page.getByRole('heading', { name: 'Alice wants to send Bob €20.' })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Start lesson' })).toBeEnabled();

  for (const label of [
    'Start lesson', 'Try without a bank', 'Let miners compete', 'Add the next block',
    'Apply the shared rules', 'Compare the trade-offs'
  ]) {
    await page.getByRole('button', { name: label }).click();
    await page.waitForTimeout(275);
  }

  await expect(page.getByRole('heading', { name: 'Neither system is free of trust or cost.' })).toBeVisible();
  await page.getByLabel('Blocks can reach nodes in different orders.').check();
  await page.getByLabel('No. Validation decides eligibility; work helps choose among valid histories.').check();
  await page.getByLabel('PoW reduces reliance on one operator but costs computation and settles more slowly.').check();
  await page.getByRole('button', { name: 'Check my understanding' }).click();
  await expect(page.getByText(/You’ve got it/)).toBeVisible();
});

test('supports backward navigation and guards rapid clicks', async ({ page }) => {
  await page.goto('/lesson');
  const start = page.getByRole('button', { name: 'Start lesson' });
  await expect(start).toBeEnabled();
  await start.dblclick();
  await expect(page.getByText('Step 2 of 7')).toBeVisible();
  await page.waitForTimeout(275);
  await page.getByRole('button', { name: 'Previous' }).click();
  await expect(page.getByText('Step 1 of 7')).toBeVisible();
});

test('shows recoverable request errors', async ({ page }) => {
  await page.route('**/api/lesson', route => route.abort());
  await page.goto('/lesson');
  await expect(page.getByRole('heading', { name: 'The network example couldn’t be prepared.' })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Try again' })).toBeVisible();
  await expect(page.getByRole('link', { name: 'Open explorer' }).first()).toHaveAttribute('href', '/');
});

test('rejects unsupported schema responses', async ({ page }) => {
  await page.route('**/api/lesson', route => route.fulfill({ json: { schema_version: 999, actors: [], node_selections: [] } }));
  await page.goto('/lesson');
  await expect(page.getByText(/unsupported network example/)).toBeVisible();
});

test('rejects incomplete schema-v1 responses before the lesson starts', async ({ page }) => {
  await page.route('**/api/lesson', route => route.fulfill({
    json: { schema_version: 1, actors: [{ id: 'node-a', label: 'Node A', role: 'validator' }], node_selections: [] }
  }));
  await page.goto('/lesson');
  await expect(page.getByText(/unsupported network example/)).toBeVisible();
  await expect(page.getByRole('button', { name: 'Start lesson' })).toBeDisabled();
});

test('retry recovers after a transient request failure', async ({ page }) => {
  let attempts = 0;
  await page.route('**/api/lesson', async route => {
    attempts += 1;
    if (attempts === 1) await route.abort();
    else await route.fallback();
  });
  await page.goto('/lesson');
  await expect(page.getByText(/Your progress is safe/)).toBeVisible();
  await page.getByRole('button', { name: 'Try again' }).click();
  await expect(page.getByText('Network ready.')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Start lesson' })).toBeEnabled();
});

test('mobile comparison tabs use keyboard navigation', async ({ page }, testInfo) => {
  test.skip(testInfo.project.name !== 'mobile', 'mobile-only behavior');
  await page.goto('/lesson');
  const bankTab = page.getByRole('tab', { name: 'Bank ledger' });
  const powTab = page.getByRole('tab', { name: 'PoW network' });
  await expect(bankTab).toHaveAttribute('aria-selected', 'true');
  await bankTab.focus();
  await page.keyboard.press('ArrowRight');
  await expect(powTab).toHaveAttribute('aria-selected', 'true');
  await expect(page.getByRole('tabpanel', { name: 'PoW network' })).toBeVisible();
});

test('embedded routes expose the expected content types', async ({ request }) => {
  for (const [path, type] of [['/lesson', 'text/html'], ['/lesson.css', 'text/css'], ['/lesson.js', 'text/javascript'], ['/api/lesson', 'application/json']]) {
    const response = await request.get(path);
    expect(response.ok()).toBeTruthy();
    expect(response.headers()['content-type']).toContain(type);
  }
});
