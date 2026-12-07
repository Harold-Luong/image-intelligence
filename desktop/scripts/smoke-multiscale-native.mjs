// Attach only to an explicitly launched test app with isolated APPDATA/WebView2 data.
// MULTISCALE_FIXTURE must contain query.png and images/{copy,upper,other}.png.
import assert from 'node:assert/strict';
import path from 'node:path';
const { chromium } = await import(process.env.PLAYWRIGHT_MODULE || 'playwright');
assert.ok(process.env.MULTISCALE_FIXTURE, 'Set MULTISCALE_FIXTURE to a dedicated synthetic test directory');
const fixture = path.resolve(process.env.MULTISCALE_FIXTURE);
const browser = await chromium.connectOverCDP(process.env.NATIVE_CDP || 'http://127.0.0.1:9236');
try {
    const context = browser.contexts()[0];
    const page = context.pages()[0];
    await page.waitForFunction(() => !!window.__TAURI_INTERNALS__);
    const report = await page.evaluate(async ({ directory, query }) => {
        const core = window.__TAURI_INTERNALS__;
        const progress = [];
        const callback = core.transformCallback(value => progress.push(value));
        const onProgress = `__CHANNEL__:${callback}`;
        const options = { threshold: null, limit: 500, exclude_query: true, exclude_exact_duplicates: false };
        const config = { full_image: true, upper_region: true, lower_region: true, cross_view: true,
            strategy: 'weighted_average', weights: [.3, .3, .25, .15] };
        const info = await core.invoke('index_image_collection', { directory, onProgress });
        const baseline = await core.invoke('retrieve_similar_images', { queryImage: query, options });
        const cold = await core.invoke('retrieve_multiscale_images', { queryImage: query, options, config, onProgress });
        const warm = await core.invoke('retrieve_multiscale_images', { queryImage: query, options,
            config: { ...config, strategy: 'global_only' }, onProgress });
        const prepared = await core.invoke('prepare_multiscale_collection', { config, onProgress });
        const excluded = await core.invoke('retrieve_multiscale_images', { queryImage: query,
            options: { ...options, exclude_exact_duplicates: true, limit: 1 }, config, onProgress });
        const previews = await core.invoke('image_view_previews', { imagePath: query });
        core.unregisterCallback(callback);
        return { info, baseline, cold, warm, prepared, excluded,
            previews: previews.map(p => ({ view: p.view, geometry: p.geometry, header: p.png.slice(0,8), bytes: p.png.length })),
            progressEvents: progress.length };
    }, { directory: path.join(fixture, 'images'), query: path.join(fixture, 'query.png') });
    assert.equal(report.info.indexed_images, 3);
    assert.equal(report.cold.results.length, 3);
    assert.deepEqual(report.cold.warnings, []);
    assert.equal(report.warm.multiscale.cache.new_multiscale_embeddings, 0);
    assert.deepEqual(report.warm.results.map(h => [h.image_path,h.similarity]), report.baseline.results.map(h => [h.image_path,h.similarity]));
    assert.equal(report.prepared.processed, 3);
    assert.equal(report.prepared.failed, 0);
    assert.equal(report.prepared.cache.new_multiscale_embeddings, 0);
    assert.equal(report.excluded.total_candidates, 2);
    assert.equal(report.excluded.results.length, 1);
    assert.equal(report.excluded.results[0].is_exact_duplicate, false);
    assert.equal(report.previews.length, 4);
    for (const preview of report.previews) assert.deepEqual(preview.header, [137,80,78,71,13,10,26,10]);
    assert.ok(report.progressEvents > 0);
    console.log(JSON.stringify({ status: 'PASS: native IPC, actual ONNX, cache, Global parity, preparation, exclusions, PNG previews and progress',
        cold_ms: report.cold.elapsed_ms, warm_ms: report.warm.elapsed_ms, cache: report.cold.multiscale.cache }, null, 2));
} finally { await browser.close(); }
