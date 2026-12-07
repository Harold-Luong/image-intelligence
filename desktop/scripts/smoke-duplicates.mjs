// Run against Vite. Uses a mocked IPC bridge; Rust tests exercise real image files.
import assert from 'node:assert/strict';
import { mkdir } from 'node:fs/promises';
const { chromium } = await import(process.env.PLAYWRIGHT_MODULE || 'playwright');
const browser = await chromium.launch({ headless: true, channel: process.env.BROWSER_CHANNEL || 'msedge' });
try {
    const page = await browser.newPage({ viewport: { width: 1280, height: 900 } });
    const errors = [];
    page.on('pageerror', error => errors.push(String(error)));
    await page.addInitScript(() => {
        const root = 'C:/fixture/';
        const file = (name, size, width, sharpness) => ({ path: root + name, size,
            content_hash: name, width, height: width * 0.75, format: 'Png', sharpness });
        const high = file('original.png', 4096, 1600, 12);
        const small = file('small.png', 1024, 800, 8);
        const compressed = { ...file('compressed.jpg', 2048, 1600, 11), format: 'Jpeg' };
        const exact = [file('copy-a.png', 512, 400, 3), file('copy-b.png', 512, 400, 3)];
        const initial = { scan_id: 1, scanned: 5, failed: 0, elapsed_ms: 40, errors: [], groups: [
            { hash: 'visual-group', kind: 'visual', files: [small, high, compressed], minimum_similarity: .985,
                recommended_path: high.path, recommendation_reason: 'Ưu tiên độ nét và độ phân giải.' },
            { hash: 'exact-group', kind: 'exact', files: exact, minimum_similarity: null,
                recommended_path: exact[0].path, recommendation_reason: 'Các bản có chất lượng giống hệt nhau.' },
        ] };
        window.mock = { calls: [], report: structuredClone(initial), partial: false, fail: false, empty: false, slow: false };
        const svg = '<svg xmlns="http://www.w3.org/2000/svg" width="320" height="240"><rect width="320" height="240" fill="#31856b"/><circle cx="160" cy="120" r="65" fill="#e6c472"/></svg>';
        window.__TAURI_INTERNALS__ = {
            transformCallback: () => 1, unregisterCallback: () => {},
            convertFileSrc: () => `data:image/svg+xml,${encodeURIComponent(svg)}`,
            invoke: async (cmd, args) => {
                window.mock.calls.push({ cmd, args });
                if (cmd === 'indexed_collection') return null;
                if (cmd === 'plugin:dialog|open') return root;
                if (cmd === 'scan_duplicate_images') {
                    if (window.mock.slow) await new Promise(resolve => setTimeout(resolve, 400));
                    window.mock.report = structuredClone(initial);
                    if (window.mock.empty) window.mock.report.groups = [];
                    return window.mock.report;
                }
                if (cmd === 'recycle_duplicate_group') {
                    if (window.mock.fail) throw new Error('Ảnh đã thay đổi. Hãy quét lại.');
                    const group = window.mock.report.groups.find(g => g.hash === args.groupHash);
                    const candidates = group.files.filter(f => f.path !== args.keepPath);
                    const failed = window.mock.partial ? candidates.slice(0, 1) : [];
                    const removed = candidates.filter(f => !failed.includes(f)).map(f => f.path);
                    group.files = group.files.filter(f => !removed.includes(f.path));
                    window.mock.report.groups = window.mock.report.groups.filter(g => g.files.length > 1);
                    return { removed, failures: failed.map(f => ({ path: f.path, message: 'Không thể chuyển tệp' })), report: window.mock.report };
                }
                throw new Error(`Unexpected IPC: ${cmd}`);
            },
        };
    });
    await page.goto(process.env.SMOKE_URL || 'http://127.0.0.1:1420');
    await page.getByRole('button', { name: 'Ảnh trùng lặp', exact: true }).click();
    const view = page.locator('.duplicate-page');
    await view.getByRole('button', { name: 'Chọn thư mục', exact: true }).click();
    await view.getByRole('button', { name: 'Tìm ảnh trùng', exact: true }).click();
    await view.getByText('Cùng ảnh · Khác phiên bản', { exact: true }).waitFor();
    await view.getByText('Trùng file (SHA-256)', { exact: true }).waitFor();
    const high = view.getByRole('radio', { name: 'Giữ lại C:/fixture/original.png', exact: true });
    const small = view.getByRole('radio', { name: 'Giữ lại C:/fixture/small.png', exact: true });
    assert.equal(await high.isChecked(), true, 'Server recommendation wins even when not first');
    assert.equal(await view.locator('.duplicate-size').innerText(), '3.5 KB');
    await small.check();
    assert.equal(await view.locator('.duplicate-size').innerText(), '6.5 KB', 'Actual removed sizes follow keeper selection');
    await view.getByRole('button', { name: 'Dọn 2 bản trùng', exact: true }).click();
    const dialog = view.getByRole('dialog');
    assert.match(await dialog.innerText(), /không phải các file giống hệt/);
    assert.match(await dialog.locator('.cleanup-keep').innerText(), /small.png/);
    await dialog.getByRole('button', { name: 'Hủy', exact: true }).click();
    assert.equal(await page.evaluate(() => window.mock.calls.filter(c => c.cmd === 'recycle_duplicate_group').length), 0);
    await view.getByRole('button', { name: 'Quét lại ảnh trùng', exact: true }).click();
    assert.equal(await high.isChecked(), true, 'A fresh scan restores best-version default');
    for (const width of [1280, 640, 390]) {
        await page.setViewportSize({ width, height: 900 });
        assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), true, `No horizontal overflow at ${width}`);
    }
    await mkdir('../output', { recursive: true });
    await page.screenshot({ path: '../output/duplicates-ui-mobile.png', fullPage: true });
    await page.setViewportSize({ width: 1280, height: 1000 });
    await page.screenshot({ path: '../output/duplicates-ui.png', fullPage: true });
    await page.evaluate(() => { window.mock.partial = true; });
    await view.getByRole('button', { name: 'Dọn 2 bản trùng', exact: true }).click();
    await dialog.getByRole('button', { name: 'Chuyển 2 tệp vào Thùng rác', exact: true }).click();
    await view.locator('.warnings').getByText('Không thể chuyển tệp').waitFor();
    assert.equal(await high.isChecked(), true);
    assert.equal(await view.locator('.duplicate-group').first().locator('.duplicate-file').count(), 2);
    await page.evaluate(() => { window.mock.partial = false; });
    await view.locator('.duplicate-group').first().getByRole('button', { name: 'Dọn 1 bản trùng', exact: true }).click();
    await dialog.getByRole('button', { name: 'Chuyển 1 tệp vào Thùng rác', exact: true }).click();
    await view.getByText('Cùng ảnh · Khác phiên bản', { exact: true }).waitFor({ state: 'hidden' });
    await view.getByRole('button', { name: 'Quét lại ảnh trùng', exact: true }).click();
    await page.evaluate(() => { window.mock.fail = true; });
    await view.getByRole('button', { name: 'Dọn 2 bản trùng', exact: true }).click();
    await dialog.getByRole('button', { name: 'Chuyển 2 tệp vào Thùng rác', exact: true }).click();
    await view.locator('.pending-banner').waitFor();
    assert.equal(await view.getByRole('button', { name: 'Dọn 2 bản trùng', exact: true }).isDisabled(), true);
    await page.evaluate(() => { window.mock.fail = false; window.mock.empty = true; window.mock.slow = true; });
    await view.getByRole('button', { name: 'Quét lại ảnh trùng', exact: true }).click();
    assert.equal(await view.getByRole('button', { name: 'Đang kiểm tra…', exact: true }).isDisabled(), true);
    await view.getByText('Không còn nhóm ảnh trùng trong kết quả', { exact: true }).waitFor();
    assert.deepEqual(errors, []);
    console.log('Duplicate UI smoke checks passed: recommendation, sizes, confirmation/cancel, rescan, partial retry, stale files, busy/empty, desktop/mobile.');
} finally {
    await browser.close();
}
