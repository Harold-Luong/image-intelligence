// Run against Vite with an external Playwright installation; no native files are changed.
import assert from 'node:assert/strict';
import { mkdir } from 'node:fs/promises';
const { chromium } = await import(process.env.PLAYWRIGHT_MODULE || 'playwright');
const browser = await chromium.launch({ headless: true, channel: process.env.BROWSER_CHANNEL || 'msedge' });
try {
    const page = await browser.newPage({ viewport: { width: 1280, height: 900 } });
    const errors = [];
    page.on('pageerror', error => errors.push(String(error)));
    await page.addInitScript(() => {
        window.mock = { calls: [], collection: null, folder: 'C:/photos/first', cancel: false, fail: false, slow: false, cleaned: false, cleanupFail: false };
        const callbacks = new Map(); let callbackId = 0;
        const svg = '<svg xmlns="http://www.w3.org/2000/svg" width="320" height="240"><rect width="320" height="240" fill="#31856b"/></svg>';
        const file = name => ({ path: `${window.mock.collection.directory}/${name}`, size: 100, content_hash: 'same', width: 320, height: 240, format: 'png', sharpness: 1 });
        const report = () => ({ scan_id: 1, scanned: 3, failed: 0, elapsed_ms: 10, errors: [], groups: window.mock.cleaned ? [] : [{ hash: 'same', kind: 'exact', minimum_similarity: null, files: [file('a.png'), file('copy.png')], recommended_path: file('a.png').path, recommendation_reason: 'Giữ một bản.' }] });
        window.__TAURI_INTERNALS__ = {
            metadata: { currentWindow: { label: 'main' }, currentWebview: { label: 'main' } },
            transformCallback: fn => { callbacks.set(++callbackId, fn); return callbackId; },
            unregisterCallback: id => callbacks.delete(id),
            convertFileSrc: () => `data:image/svg+xml,${encodeURIComponent(svg)}`,
            invoke: async (cmd, args) => {
                window.mock.calls.push({ cmd, args });
                if (cmd === 'plugin:event|listen') return args.handler;
                if (cmd === 'indexed_collection') return window.mock.collection;
                if (cmd === 'plugin:dialog|open') return window.mock.cancel ? null : args.options.directory ? window.mock.folder : ['C:/sample.png'];
                if (cmd === 'authorize_reference_images') return { paths: args.imagePaths, warnings: [] };
                if (cmd === 'index_image_collection') {
                    window.mock.collection = null;
                    if (window.mock.slow) await new Promise(resolve => setTimeout(resolve, 500));
                    if (window.mock.fail) throw new Error('Không đọc được thư mục');
                    const count = window.mock.cleaned ? 2 : 3;
                    return window.mock.collection = { directory: args.directory, indexed_images: count, total_images: count, failed: 0, inferred: 0, cache_hits: count, warnings: [] };
                }
                if (cmd === 'recluster_images') {
                    if (!window.mock.collection) throw new Error('No library');
                    return { total: 3, processed: 3, failed: 0, elapsed_ms: 1, threshold: args.threshold, cache_hits: 3, inferred: 0, errors: [], groups: [{ id: 1, representative: file('a.png').path, average_similarity: .9, minimum_similarity: .9, similarity_matrix: null, images: [{ path: file('a.png').path, similarity: 1 }, { path: file('copy.png').path, similarity: .9 }] }] };
                }
                if (cmd === 'retrieve_reference_images') {
                    if (!window.mock.collection) throw new Error('No library');
                    const options = args.request.options;
                    return { query_image: args.request.query_images[0], query_width: 320, query_height: 240, directory: window.mock.collection.directory, total_indexed: 3, total_candidates: 3, total_matches: 1, returned_results: 1, threshold: options.threshold, limit: options.limit, query_cache_hit: true, elapsed_ms: 1, warnings: [], results: [{ rank: 1, image_path: file('a.png').path, file_name: 'a.png', similarity: .9, is_exact_duplicate: false }] };
                }
                if (cmd === 'scan_duplicate_images') {
                    if (!window.mock.collection) throw new Error('No library');
                    return report();
                }
                if (cmd === 'recycle_duplicate_group') {
                    if (window.mock.cleanupFail) throw new Error('Tệp đã thay đổi');
                    const removed = [file('copy.png').path];
                    window.mock.cleaned = true;
                    const outcome = { removed, failures: [], report: report() };
                    window.mock.collection = null;
                    return outcome;
                }
                throw new Error(`Unexpected command ${cmd}`);
            },
        };
    });
    await page.goto(process.env.SMOKE_URL || 'http://localhost:1420');
    const library = page.locator('.shared-library');
    const groups = page.locator('.scan-page');
    const retrieval = page.locator('.retrieval-page');
    const duplicates = page.locator('.duplicate-page');
    const navigate = name => page.getByRole('navigation').getByRole('button', { name, exact: true }).click();
    const count = command => page.evaluate(command => window.mock.calls.filter(call => call.cmd === command).length, command);
    const set = values => page.evaluate(values => Object.assign(window.mock, values), values);
    const ready = () => library.getByText(/ảnh sẵn sàng tìm kiếm và phân nhóm/).waitFor();

    assert.equal(await groups.getByRole('button', { name: 'Nhóm ảnh', exact: true }).isDisabled(), true);
    await navigate('Ảnh trùng lặp');
    assert.equal(await duplicates.getByRole('button', { name: 'Kiểm tra ảnh trùng', exact: true }).isDisabled(), true);
    await library.getByRole('button', { name: 'Chọn và quét thư mục' }).click();
    await ready();
    assert.equal(await count('index_image_collection'), 1);
    assert.equal(await page.getByRole('button', { name: 'Đổi thư mục', exact: true }).count(), 1);

    await navigate('Nhóm ảnh giống nhau');
    await groups.getByRole('button', { name: 'Nhóm ảnh', exact: true }).click();
    await groups.locator('.group-panel').waitFor();
    await groups.locator('#similarity-threshold').fill('0.9');
    await groups.getByRole('button', { name: 'Áp dụng cách nhóm mới', exact: true }).click();
    assert.equal(await count('recluster_images'), 2);
    assert.equal(await count('scan_images'), 0);
    assert.equal(await count('index_image_collection'), 1);

    await navigate('Tìm ảnh giống mẫu');
    await retrieval.locator('.image-picker').click();
    await retrieval.getByRole('button', { name: 'Tìm ảnh', exact: true }).click();
    await retrieval.locator('.thumbnail-card').waitFor();
    assert.equal(await count('index_image_collection'), 1);
    assert.equal(await retrieval.locator('#retrieval-threshold').isVisible(), false);
    await retrieval.locator('#retrieval-filter').fill('0.85');
    await retrieval.getByText('Tùy chọn nâng cao', { exact: true }).click();
    assert.equal(await retrieval.locator('#retrieval-threshold').inputValue(), '0.85');
    await retrieval.getByText('Tùy chọn nâng cao', { exact: true }).click();

    await navigate('Ảnh trùng lặp');
    await duplicates.getByRole('button', { name: 'Kiểm tra ảnh trùng', exact: true }).click();
    await duplicates.locator('.duplicate-group').waitFor();
    const duplicateArgs = await page.evaluate(() => window.mock.calls.find(call => call.cmd === 'scan_duplicate_images').args);
    assert.equal('directory' in duplicateArgs, false, 'Duplicates must use the backend library, not their own folder');
    assert.equal(await count('index_image_collection'), 1);
    await navigate('Nhóm ảnh giống nhau');
    assert.equal(await groups.locator('.group-panel').count(), 1, 'Tab changes preserve results');

    await set({ cancel: true });
    await library.getByRole('button', { name: 'Đổi thư mục', exact: true }).click();
    assert.equal(await groups.locator('.group-panel').count(), 1, 'Cancel keeps the current library');
    assert.equal(await count('index_image_collection'), 1);
    await set({ cancel: false, folder: 'C:/photos/second', slow: true });
    await library.getByRole('button', { name: 'Đổi thư mục', exact: true }).click();
    await library.getByRole('progressbar').waitFor();
    assert.equal(await page.getByRole('navigation').getByRole('button').first().isDisabled(), true);
    assert.equal(await groups.locator('.group-panel').count(), 0);
    assert.equal(await duplicates.locator('.duplicate-group').count(), 0);
    assert.equal(await retrieval.locator('.thumbnail-card').count(), 0);
    await ready();
    assert.match(await library.innerText(), /C:\/photos\/second/);
    await set({ slow: false, fail: true });
    await library.getByRole('button', { name: 'Cập nhật thư mục', exact: true }).click();
    await library.getByRole('alert').waitFor();
    assert.equal(await groups.getByRole('button', { name: 'Nhóm ảnh', exact: true }).isDisabled(), true);
    await set({ fail: false });
    await library.getByRole('button', { name: 'Quét lại thư mục', exact: true }).click();
    await ready();

    await navigate('Ảnh trùng lặp');
    await duplicates.getByRole('button', { name: 'Kiểm tra ảnh trùng', exact: true }).click();
    await duplicates.getByRole('button', { name: 'Dọn 1 bản trùng', exact: true }).click();
    const beforeCleanup = await count('index_image_collection');
    await duplicates.getByRole('dialog').getByRole('button', { name: 'Chuyển 1 tệp vào Thùng rác', exact: true }).click();
    await library.getByText('Đã cập nhật thư mục sau khi dọn ảnh.', { exact: false }).waitFor();
    assert.equal(await count('index_image_collection'), beforeCleanup + 1);
    assert.equal(await duplicates.locator('.duplicate-group').count(), 0);
    assert.match(await library.innerText(), /2 ảnh sẵn sàng/);
    await duplicates.getByRole('button', { name: 'Kiểm tra ảnh trùng', exact: true }).click();
    assert.equal(await duplicates.locator('.duplicate-group').count(), 0);

    // A failed cleanup still refreshes the shared source and must retain its error message.
    await set({ cleaned: false, cleanupFail: true });
    await duplicates.getByRole('button', { name: 'Kiểm tra lại ảnh trùng', exact: true }).click();
    await duplicates.getByRole('button', { name: 'Dọn 1 bản trùng', exact: true }).click();
    await duplicates.getByRole('dialog').getByRole('button', { name: 'Chuyển 1 tệp vào Thùng rác', exact: true }).click();
    await duplicates.getByText('Không thể hoàn tất dọn ảnh:', { exact: false }).waitFor();
    await ready();
    await navigate('Tìm ảnh giống mẫu');
    assert.equal(await retrieval.locator('.reference-card').count(), 0, 'Cleanup clears potentially missing samples');
    await navigate('So sánh ảnh');
    assert.equal(await library.isVisible(), false, 'Two-file comparison remains independent of the library');
    await navigate('Nhóm ảnh giống nhau');
    await mkdir('../output', { recursive: true });
    await page.screenshot({ path: '../output/shared-library-desktop.png', fullPage: true });
    await page.setViewportSize({ width: 390, height: 844 });
    assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), true);
    await page.screenshot({ path: '../output/shared-library-mobile.png', fullPage: true });
    assert.deepEqual(errors, []);
    console.log('PASS: one shared scan, grouping reuse, retrieval, duplicate scope, tab preservation, folder replacement/cancel, busy lock, failure/retry, cleanup refresh/error, independent comparison, mobile layout.');
} finally {
    await browser.close();
}
