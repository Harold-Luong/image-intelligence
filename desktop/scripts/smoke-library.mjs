// Native integration test. Launch the app with IMAGE_INTELLIGENCE_DATA_DIR pointing
// at an isolated fixture root. Never attach this test to a normal user session.
import assert from 'node:assert/strict';
import fs from 'node:fs/promises';
import path from 'node:path';
const { chromium } = await import(process.env.PLAYWRIGHT_MODULE || 'playwright');
assert.ok(process.env.LIBRARY_SMOKE_DATA, 'Provide the isolated app data root');
assert.ok(process.env.LIBRARY_SMOKE_IMAGES, 'Provide the isolated source fixture directory');
await fs.access(path.join(process.env.LIBRARY_SMOKE_DATA, 'data', 'embeddings.db'));
const browser = await chromium.connectOverCDP(process.env.NATIVE_CDP || 'http://127.0.0.1:9251');
try {
    const page = browser.contexts()[0].pages()[0];
    const errors = []; page.on('pageerror', e => errors.push(String(e)));
    await page.reload();
    await page.waitForFunction(() => !!window.__TAURI_INTERNALS__);
    await page.locator('.library-toggle').click();
    await page.getByRole('button', { name: /Chọn và quét thư mục|Đổi thư viện/, exact: true }).waitFor();
    await page.waitForFunction(() => !document.querySelector('.shared-library')?.getAttribute('aria-busy') || document.querySelector('.shared-library')?.getAttribute('aria-busy') === 'false');
    await page.waitForFunction(() => {
        const query = document.querySelector('#face-search-query');
        return query && !query.disabled;
    });
    await page.waitForFunction(() => !document.querySelector('.shared-library button.primary')?.disabled);
    const warm = process.argv.includes('--warm');
    const report = await page.evaluate(async ({ directory, warm, maintenance }) => {
        const ipc = window.__TAURI_INTERNALS__;
        const invoke = (cmd, args = {}) => ipc.invoke(cmd, args).catch(e => { throw new Error(`${cmd}: ${String(e)}`); });
        const callback = ipc.transformCallback(() => {});
        const onProgress = `__CHANNEL__:${callback}`;
        const config = { mode: 'all', recursive: true, strict: true, face: { threshold: .6, multiscale: true, max_side: 1280, local_nms: .3, global_nms: .3 } };
        const before = await invoke('library_current');
        if (warm && !before.library) throw new Error('Restart lost durable membership');
        const result = await invoke('library_index', { action: 'start', directory, config, jobId: null, onProgress });
        const files = await invoke('library_files', { scanId: result.job.id, after: '', failuresOnly: false });
        const faces = await invoke('face_library_snapshot');
        const faceStatus = await invoke('face_cache_status');
        const groups = await invoke('recluster_images', { threshold: .8 });
        const storage = await invoke('library_storage');
        // Controls on a separate connection must work while the indexer is active.
        async function stopAtBoundary(action) {
            let request;
            const callback = ipc.transformCallback(payload => {
                const job = payload.message ?? payload;
                if (job.state === 'pending') request = invoke('library_control', { jobId: job.id, action });
            });
            const result = await invoke('library_index', { action: 'start', directory, config, jobId: null, onProgress: `__CHANNEL__:${callback}` });
            await request;
            return result;
        }
        const paused = await stopAtBoundary('pause');
        const continued = await invoke('library_index', { action: 'resume', directory: null, config: null, jobId: paused.job.id, onProgress });
        const cancelled = await stopAtBoundary('cancel');
        const resumed = await invoke('library_index', { action: 'resume', directory: null, config: null, jobId: cancelled.job.id, onProgress });
        const clearing = [];
        if (maintenance) {
            for (const model of ['sface', 'yunet', 'dinov2']) {
                await invoke('library_maintain', { action: model, confirmed: true });
                const cleared = await invoke('library_storage');
                const rebuilt = await invoke('library_index', { action: 'start', directory, config, jobId: null, onProgress });
                clearing.push({ model, cleared, rebuilt });
            }
            await invoke('library_maintain', { action: 'orphans', confirmed: true });
        }
        return { before, result, files, faces, faceStatus, groups, storage, paused, continued, cancelled, resumed, clearing };
    }, { directory: process.env.LIBRARY_SMOKE_IMAGES, warm, maintenance: process.argv.includes('--maintenance') });
    assert.equal(report.result.job.state, 'completed');
    assert.equal(report.result.job.failed, 1);
    assert.equal(report.files.length, report.result.job.total);
    assert.ok(report.faces.faces.length > 0, 'Must exercise SFace with a real detected face');
    assert.equal(report.faceStatus.counters.yunet_inferences, 0, 'Restoration must not run YuNet');
    assert.equal(report.faceStatus.counters.sface_inferences, 0, 'Restoration must not run SFace');
    assert.equal(report.paused.job.state, 'paused');
    assert.equal(report.paused.current.library.scan_id, report.result.job.id);
    assert.equal(report.continued.job.state, 'completed');
    assert.equal(report.cancelled.job.state, 'cancelled');
    assert.equal(report.cancelled.current.library.scan_id, report.continued.job.id);
    assert.equal(report.resumed.job.state, 'completed');
    if (warm) {
        assert.equal(report.result.visual_inferences, 0);
        assert.equal(report.result.face_counters.yunet_inferences, 0);
        assert.equal(report.result.face_counters.sface_inferences, 0);
    }
    for (const { model, cleared, rebuilt } of report.clearing) {
        assert.equal(rebuilt.job.state, 'completed');
        assert.equal(rebuilt.job.failed, 1);
        assert.equal(rebuilt.visual_inferences > 0, model === 'dinov2');
        assert.equal(rebuilt.face_counters.yunet_inferences > 0, model === 'yunet');
        assert.equal(rebuilt.face_counters.sface_inferences > 0, model === 'sface');
        if (model === 'sface') { assert.equal(cleared.face_vectors, 0); assert.ok(cleared.detection_sets > 0); }
        if (model === 'yunet') { assert.equal(cleared.candidate_sets, 0); assert.equal(cleared.detection_sets, 0); assert.ok(cleared.face_vectors > 0); }
        if (model === 'dinov2') { assert.equal(cleared.visual_vectors, 0); assert.ok(cleared.face_vectors > 0); }
    }
    await page.reload();
    await page.getByRole('button', { name: 'Cập nhật thư viện', exact: true }).waitFor();
    await page.getByRole('button', { name: 'Cập nhật thư viện', exact: true }).click();
    await page.getByText(/^Đã lưu \d+ ảnh;/).waitFor();
    await page.waitForFunction(() => !document.querySelector('.shared-library button.primary')?.disabled);
    await page.getByRole('button', { name: 'Xem danh sách ảnh', exact: true }).click();
    await page.locator('.shared-library tbody tr').first().waitFor();
    assert.equal(await page.locator('.shared-library tbody tr').count(), report.files.length);
    await page.getByLabel('Chỉ hiển thị lỗi', { exact: true }).check();
    await page.waitForFunction(() => document.querySelectorAll('.shared-library tbody tr').length === 1);
    await page.getByText('Dung lượng và quản lý cache', { exact: true }).click();
    await page.getByRole('button', { name: 'Xem thống kê', exact: true }).click();
    await page.getByText(/dinov2-small.onnx:/).waitFor();
    // Selecting destructive actions must show confirmation without sending a mutation.
    await page.getByLabel('Thao tác cache', { exact: true }).selectOption('sface');
    await page.getByRole('button', { name: 'Xác nhận thực hiện', exact: true }).waitFor();
    await page.getByRole('button', { name: 'Bỏ qua', exact: true }).click();
    for (const width of [1280, 640]) {
        await page.setViewportSize({ width, height: 900 });
        assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), true, `Horizontal overflow at ${width}`);
    }
    assert.deepEqual(errors, []);
    await fs.writeFile(path.join(process.env.LIBRARY_SMOKE_DATA, warm ? 'warm-report.json' : 'cold-report.json'), JSON.stringify(report, null, 2));
    await page.evaluate(() => window.scrollTo(0, 0));
    await page.screenshot({ path: path.join(process.env.LIBRARY_SMOKE_DATA, warm ? 'warm-ui.png' : 'cold-ui.png'), fullPage: true });
    console.log(`PASS: ${warm ? 'restart/warm' : 'cold'} native library, grouping, face restoration, pause/cancel/resume, failures, pagination UI, storage and confirmation${report.clearing.length ? ', selective clear/rebuild and orphan cleanup' : ''}.`);
} finally { await browser.close(); }
