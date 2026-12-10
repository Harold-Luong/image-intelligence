// Attach only to an explicitly launched app with isolated APPDATA/LOCALAPPDATA.
// FACE_CACHE_FIXTURE contains only test copies; --warm expects the same app data after restart.
import assert from 'node:assert/strict';
import fs from 'node:fs/promises';
import path from 'node:path';
const { chromium } = await import(process.env.PLAYWRIGHT_MODULE || 'playwright');
assert.ok(process.env.FACE_CACHE_FIXTURE, 'Set FACE_CACHE_FIXTURE to an isolated image folder');
const browser = await chromium.connectOverCDP(process.env.NATIVE_CDP || 'http://127.0.0.1:9247');
try {
    const page = browser.contexts()[0].pages()[0];
    await page.waitForFunction(() => !!window.__TAURI_INTERNALS__);
    const warm = process.argv.includes('--warm');
    const report = await page.evaluate(async ({ directory, warm }) => {
        const ipc = window.__TAURI_INTERNALS__;
        const callback = ipc.transformCallback(() => {});
        const onProgress = `__CHANNEL__:${callback}`;
        const config = { threshold: .6, multiscale: true, max_side: 1280, local_nms: .3, global_nms: .3 };
        const before = await ipc.invoke('face_cache_status');
        await ipc.invoke('set_face_cache_verification', { strict: true });
        const first = await ipc.invoke('scan_face_library', { requestId: crypto.randomUUID(), directory, config, onProgress });
        const after = await ipc.invoke('face_cache_status');
        const repeated = await ipc.invoke('scan_face_library', { requestId: crypto.randomUUID(), directory, config, onProgress });
        const again = await ipc.invoke('face_cache_status');
        const source = first.faces[0]?.source_path;
        if (!source) throw new Error('Fixture must include at least one detected face');
        const query = await ipc.invoke('process_face_image', { requestId: crypto.randomUUID(), path: source, config, onProgress });
        const result = await ipc.invoke('search_face_library', {
            requestId: crypto.randomUUID(), scanId: repeated.scan_id,
            query: { processing_id: query.id, face_ids: [] }, threshold: .5, excludeQueryImage: false,
        });
        const filtered = await ipc.invoke('search_face_library', {
            requestId: crypto.randomUUID(), scanId: repeated.scan_id,
            query: { processing_id: query.id, face_ids: [] }, threshold: .9, excludeQueryImage: false,
        });
        const final = await ipc.invoke('face_cache_status');
        ipc.unregisterCallback(callback);
        return { warm, before, after, again, final, faces: first.faces.length,
            images: first.total_images, resultCount: result.images.length, filteredCount: filtered.images.length };
    }, { directory: path.resolve(process.env.FACE_CACHE_FIXTURE), warm });
    assert.ok(report.faces > 0);
    assert.ok(report.resultCount >= report.filteredCount);
    assert.equal(report.after.counters.yunet_inferences, report.again.counters.yunet_inferences);
    assert.equal(report.after.counters.sface_inferences, report.again.counters.sface_inferences);
    assert.equal(report.again.counters.yunet_inferences, report.final.counters.yunet_inferences);
    assert.equal(report.again.counters.sface_inferences, report.final.counters.sface_inferences);
    if (warm) {
        assert.equal(report.after.counters.yunet_inferences, 0);
        assert.equal(report.after.counters.sface_inferences, 0);
        assert.equal(report.before.strict_verification, true);
    }
    await page.getByRole('button', { name: 'Khuôn mặt', exact: true }).click();
    const details = page.locator('.face-cache-settings');
    await details.locator(':scope > summary').click();
    await details.locator('details > summary').click();
    await details.getByRole('button', { name: 'Cập nhật thống kê' }).click();
    await page.waitForFunction(() => document.body.innerText.includes('Số lần chạy YuNet:'));
    await page.screenshot({ path: `output/face-cache-ui${warm ? '-warm' : ''}.png`, fullPage: true });
    await fs.writeFile(`output/face-cache-native${warm ? '-warm' : ''}.json`, JSON.stringify(report, null, 2));
    console.log(JSON.stringify(report, null, 2));
} finally {
    await browser.close();
}
