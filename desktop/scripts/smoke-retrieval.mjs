// Browser-only UI checks with a mocked Tauri bridge; native inference is tested in Rust.
// Start Vite first. Requires an externally installed Playwright + Chromium/Edge.
import assert from 'node:assert/strict';
import { mkdir } from 'node:fs/promises';
await mkdir('../output', { recursive: true });
const { chromium } = await import(process.env.PLAYWRIGHT_MODULE || 'playwright');
const browser = await chromium.launch({ headless: true, channel: process.env.BROWSER_CHANNEL || 'msedge' });
try {
    const page = await browser.newPage({ viewport: { width: 1280, height: 820 } });
    const errors = [];
    page.on('pageerror', e => errors.push(String(e)));
    await page.addInitScript(() => {
        window.mock = { collection: null, calls: [], fail: false, empty: false, slow: false };
        const info = { directory: 'C:/fixture/collection', indexed_images: 3, total_images: 3,
            failed: 0, cache_hits: 2, inferred: 1, warnings: [] };
        const svg = '<svg xmlns="http://www.w3.org/2000/svg" width="320" height="240"><rect width="320" height="240" fill="#31856b"/></svg>';
        window.__TAURI_INTERNALS__ = {
            transformCallback: () => 1, unregisterCallback: () => {},
            convertFileSrc: () => `data:image/svg+xml,${encodeURIComponent(svg)}`,
            invoke: async (cmd, args) => {
                window.mock.calls.push({ cmd, args });
                if (cmd === 'indexed_collection') return window.mock.collection;
                if (cmd === 'plugin:dialog|open') return args.options.directory ? info.directory : 'C:/outside/query.png';
                if (cmd === 'index_image_collection') { window.mock.collection = info; return info; }
                if (cmd === 'scan_images') {
                    window.mock.collection = { ...info, directory: 'C:/fixture/rescanned' };
                    return { total: 3, processed: 3, failed: 0, elapsed_ms: 1, threshold: args.threshold,
                        groups: [], errors: [], cache_hits: 3, inferred: 0 };
                }
                const cache = { global_cache_hits: 3, multiscale_cache_hits: 9, memory_hits: 8, new_global_embeddings: 0, new_multiscale_embeddings: 0, identical_views_reused: 0 };
                if (cmd === 'prepare_multiscale_collection') return { processed: 3, failed: 0, elapsed_ms: 50, cache, warnings: [] };
                if (cmd === 'image_view_previews') return ['global','full_image','upper_region','lower_region'].map(view => ({ view,
                    png: Array.from(atob('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+a/b8AAAAASUVORK5CYII='), c => c.charCodeAt(0)),
                    geometry: { source_region: [0,0,320,240], resized_size: [224,168], resized_crop: null, padding: [0,28,0,28] } }));
                if (cmd === 'retrieve_similar_images' || cmd === 'retrieve_multiscale_images') {
                    if (window.mock.slow) await new Promise(resolve => setTimeout(resolve, 500));
                    if (window.mock.fail) throw new Error('Ảnh mẫu không còn tồn tại');
                    const hits = window.mock.empty ? [] : [
                        { rank: 1, image_path: 'C:/fixture/collection/copy.png', file_name: 'copy.png', similarity: 1, is_exact_duplicate: true },
                        { rank: 2, image_path: 'C:/fixture/collection/other.png', file_name: 'other.png', similarity: .85, is_exact_duplicate: false },
                    ];
                    const multiscale = cmd === 'retrieve_multiscale_images' ? { search_mode: 'multi_scale', configuration: args.config, cache, feature_extraction_ms: 10, similarity_ms: 2, sort_ms: 0 } : undefined;
                    if (multiscale) for (const hit of hits) hit.multiscale = { global_similarity: .6, full_image_similarity: .7, upper_region_similarity: .8, lower_region_similarity: .5,
                        best_cross_view_similarity: .95, best_match: { query_view: 'full_image', candidate_view: 'upper_region', similarity: .95 }, final_similarity: hit.similarity,
                        comparisons: [{ query_view: 'global', candidate_view: 'global', similarity: .6 }, { query_view: 'full_image', candidate_view: 'upper_region', similarity: .95 }],
                        available_views: ['global','full_image','upper_region','lower_region'], missing_query_views: [], missing_candidate_views: [], applied_weights: [.3,.3,.25,.15], degraded: false };
                    return { multiscale, query_image: args.queryImage, query_width: 320, query_height: 240,
                        directory: info.directory, total_indexed: 3, total_candidates: 2, total_matches: hits.length,
                        returned_results: hits.length, threshold: args.options.threshold, limit: args.options.limit,
                        query_cache_hit: true, elapsed_ms: 12, results: hits, warnings: ['missing.png: file missing; re-index.'] };
                }
                throw new Error(`Unexpected command: ${cmd}`);
            },
        };
    });
    await page.goto(process.env.SMOKE_URL || 'http://127.0.0.1:1420');
    await page.getByRole('button', { name: 'Tìm ảnh tương đồng', exact: true }).click();
    const view = page.locator('.retrieval-page');
    const search = view.getByRole('button', { name: 'Tìm ảnh', exact: true });
    assert.equal(await search.isDisabled(), true);
    await view.getByRole('button', { name: 'Chọn thư mục và lập chỉ mục' }).click();
    await view.getByRole('button', { name: 'Lập chỉ mục lại', exact: true }).waitFor();
    await view.locator('.image-picker').click();
    await search.click();
    await view.getByText('Trùng SHA-256', { exact: true }).waitFor();
    assert.equal(await view.locator('.thumbnail-card').count(), 2);
    assert.equal(await view.locator('.thumbnail-card img[loading="lazy"]').count(), 2);
    assert.match(await view.innerText(), /320 × 240/);
    const lastOptions = () => page.evaluate(() => window.mock.calls.filter(c => c.cmd === 'retrieve_similar_images').at(-1).args.options);
    assert.deepEqual(await lastOptions(), { threshold: .7, limit: 100, exclude_query: true, exclude_exact_duplicates: false });
    await view.getByRole('button', { name: 'Xem ảnh copy.png' }).click();
    assert.equal(await view.getByRole('dialog').isVisible(), true);
    await view.getByRole('button', { name: 'Đóng ảnh' }).click();
    await view.getByLabel('Chế độ tìm kiếm').selectOption('threshold');
    await view.locator('.pending-banner').waitFor();
    await search.click();
    await view.locator('.thumbnail-card').first().waitFor();
    assert.equal((await lastOptions()).limit, null);
    await view.getByLabel('Chế độ tìm kiếm').selectOption('topk');
    await view.getByLabel('Số kết quả tối đa').selectOption('custom');
    await view.getByLabel('Giới hạn tùy chọn').fill('0');
    assert.equal(await search.isDisabled(), true);
    await view.getByLabel('Giới hạn tùy chọn').fill('2');
    await view.getByLabel('Bỏ các tệp trùng SHA-256 với ảnh mẫu').check();
    await view.getByLabel('Bỏ chính ảnh mẫu').uncheck();
    await page.evaluate(() => { window.mock.slow = true; });
    await search.click();
    assert.equal(await page.getByRole('button', { name: 'So sánh ảnh', exact: true }).isDisabled(), true);
    await view.getByRole('button', { name: 'Đang tìm…' }).waitFor({ state: 'hidden' });
    assert.deepEqual(await lastOptions(), { threshold: null, limit: 2, exclude_query: false, exclude_exact_duplicates: true });
    await view.getByRole('button', { name: 'Dùng other.png làm ảnh mẫu' }).click();
    assert.equal(await view.locator('.thumbnail-card').count(), 0);
    await search.click();
    await view.locator('.thumbnail-card').first().waitFor();
    assert.equal(await page.evaluate(() => window.mock.calls.filter(c => c.cmd === 'retrieve_similar_images').at(-1).args.queryImage), 'C:/fixture/collection/other.png');
    for (const width of [1280, 640]) {
        await page.setViewportSize({ width, height: 820 });
        assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), true);
    }
    await page.screenshot({ path: '../output/retrieval-ui.png', fullPage: true });
    await page.evaluate(() => { window.mock.fail = true; });
    await search.click();
    await view.getByRole('alert').waitFor();
    assert.match(await view.getByRole('alert').innerText(), /không còn tồn tại/);
    await page.evaluate(() => { window.mock.fail = false; window.mock.empty = true; });
    await search.click();
    await view.getByRole('heading', { name: 'Không có ảnh phù hợp' }).waitFor();
    await page.getByRole('button', { name: 'Quét thư mục', exact: true }).click();
    const scanner = page.locator('.scan-page');
    await scanner.locator('.folder-picker').click();
    await scanner.getByRole('button', { name: 'Bắt đầu quét' }).click();
    await page.getByRole('button', { name: 'Tìm ảnh tương đồng', exact: true }).click();
    await view.getByText('C:/fixture/rescanned', { exact: true }).waitFor();
    assert.equal(await view.locator('.thumbnail-card').count(), 0);
    await view.getByRole('button', { name: 'Lập chỉ mục lại', exact: true }).click();
    await page.getByRole('button', { name: 'Quét thư mục', exact: true }).click();
    assert.equal(await scanner.getByRole('button', { name: 'Nhóm lại ảnh', exact: true }).count(), 0);
    await page.getByRole('button', { name: 'Tìm ảnh tương đồng', exact: true }).click();
    await page.evaluate(() => { window.mock.empty = false; window.mock.slow = false; });
    await view.getByLabel('Phương pháp tìm kiếm').selectOption('multi_scale');
    await view.getByRole('button', { name: 'Xem các vùng ảnh mẫu', exact: true }).click();
    await view.locator('.retrieval-query .view-preview-grid img').first().waitFor();
    assert.equal(await view.locator('.retrieval-query .view-preview-grid img').count(), 4);
    await view.getByRole('button', { name: 'Chuẩn bị multi-scale cho bộ ảnh', exact: true }).click();
    await view.getByText(/Đã chuẩn bị 3 ảnh/).waitFor();
    for (const strategy of ['global_only','weighted_average','maximum_similarity','balanced']) {
        await view.getByLabel('Cách tính điểm').selectOption(strategy);
        await search.click();
        await view.locator('.thumbnail-card').first().waitFor();
        const config = await page.evaluate(() => window.mock.calls.filter(c => c.cmd === 'retrieve_multiscale_images').at(-1).args.config);
        assert.equal(config.strategy, strategy);
    }
    await view.getByRole('button', { name: 'Xem chi tiết điểm và vùng', exact: true }).first().click();
    await view.locator('.score-detail .view-comparison img').first().waitFor();
    assert.equal(await view.locator('.score-detail .view-comparison img').count(), 2);
    assert.equal(await view.locator('.score-detail tbody tr').count(), 2);
    await view.getByLabel('Cross-view (Toàn ảnh ↔ Trên/Dưới)', { exact: true }).uncheck();
    await view.locator('.pending-banner').first().waitFor();
    await view.getByLabel('Cách tính điểm').selectOption('weighted_average');
    await view.locator('.weight-controls summary').click();
    for (const input of await view.locator('.weight-controls input').all()) await input.fill('0');
    assert.equal(await search.isDisabled(), true);
    await view.getByRole('button', { name: 'Đặt lại mặc định multi-scale', exact: true }).click();
    assert.equal(await search.isDisabled(), false);
    await view.getByLabel('Vùng dưới 65%', { exact: true }).first().uncheck();
    await search.click();
    await view.locator('.thumbnail-card').first().waitFor();
    assert.equal(await page.evaluate(() => window.mock.calls.filter(c => c.cmd === 'retrieve_multiscale_images').at(-1).args.config.lower_region), false);
    for (const width of [1280,640]) {
        await page.setViewportSize({ width, height: 820 });
        assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), true);
    }
    await page.screenshot({ path: '../output/multiscale-ui.png', fullPage: true });
    await view.getByLabel('Phương pháp tìm kiếm').selectOption('standard');
    await search.click();
    await view.locator('.thumbnail-card').first().waitFor();
    assert.equal(await view.getByRole('button', { name: 'Xem chi tiết điểm và vùng', exact: true }).count(), 0);
    assert.deepEqual(errors, []);
    console.log('PASS: Standard regression checks; multi-scale modes, view previews, preparation, four scorers, detailed pairs, weights/reset, pending settings, enabled views, responsive layout and return to Standard; no browser errors.');
} finally {
    await browser.close();
}
