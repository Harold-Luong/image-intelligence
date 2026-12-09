// Browser UI regression with mocked Tauri IPC. Does not test native model inference.
// Run from desktop with Vite running, PLAYWRIGHT_MODULE pointing to an external installation.
import assert from 'node:assert/strict';
import { mkdir } from 'node:fs/promises';
const { chromium } = await import(process.env.PLAYWRIGHT_MODULE || 'playwright');
const browser = await chromium.launch({ headless: true, channel: process.env.BROWSER_CHANNEL || 'msedge' });
const output = '../output/search-workspace';
await mkdir(output, { recursive: true });
try {
    const page = await browser.newPage({ viewport: { width: 1440, height: 1000 } });
    page.setDefaultTimeout(10000);
    const errors = [];
    page.on('pageerror', e => errors.push(String(e)));
    await page.addInitScript(() => {
        window.mock = { calls: [], selection: 'C:/samples/mountain.jpg', faceCount: 2, fail: false, empty: false, slow: false, cancel: false, available: !location.search.includes('empty-library'), listeners: {} };
        const callbacks = new Map(); let callbackId = 0;
        const config = { threshold: .6, multiscale: true, max_side: 1280, local_nms: .3, global_nms: .3 };
        const info = { directory: 'C:/photos/Travel', indexed_images: 48, total_images: 48, failed: 0, cache_hits: 48, inferred: 0, warnings: [] };
        const folder = { scan_id: 'scan-1', directory: info.directory, config, threshold: .5, total_images: 48, processed_images: 48, failed_images: 0, failed_faces: 0, faces: [], groups: [], excluded_ids: [], issues: [], no_face_images: [], images_with_faces: 40, scan_elapsed_ms: 0, grouping_elapsed_ms: 0 };
        const current = () => ({ library: window.mock.available ? { id: 'library-1', directory: info.directory, scan_id: 1, total: 48, config: { mode: 'all', recursive: true, strict: false, face: config } } : null, collection: window.mock.available ? info : null, warnings: [] });
        window.__TAURI_INTERNALS__ = {
            metadata: { currentWindow: { label: 'main' }, currentWebview: { label: 'main' } },
            transformCallback: fn => { callbacks.set(++callbackId, fn); return callbackId; },
            unregisterCallback: id => callbacks.delete(id),
            convertFileSrc: path => {
                const tint = path.includes('lake') ? '#80b4aa' : path.includes('forest') ? '#9baf83' : '#c6b48b';
                const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="600" height="450"><rect width="600" height="450" fill="${tint}"/><circle cx="445" cy="102" r="45" fill="#f2e4bd"/><path d="M0 340 190 110 350 340 480 230 600 350V450H0" fill="#3d5b4c"/><path d="m137 176 53-66 49 70-49-23z" fill="#e5e4d9"/><path d="M0 360q180-50 300 10t300-20v100H0" fill="#253f39"/></svg>`;
                return `data:image/svg+xml,${encodeURIComponent(svg)}`;
            },
            invoke: async (cmd, args = {}) => {
                window.mock.calls.push({ cmd, args });
                if (cmd === 'plugin:event|listen') { window.mock.listeners[args.event] = callbacks.get(args.handler); return args.handler; }
                if (cmd === 'plugin:event|unlisten') return;
                if (cmd === 'library_current') return current();
                if (cmd === 'library_history') return [];
                if (cmd === 'face_library_snapshot') return window.mock.available ? folder : null;
                if (cmd === 'face_folder_snapshot') return null;
                if (cmd === 'library_index') {
                    window.mock.available = true;
                    return { job: { id: 1, state: 'completed', total: 48, processed: 48, failed: 0 }, current: current() };
                }
                if (cmd === 'plugin:dialog|open') return args.options.directory ? info.directory : window.mock.selection;
                if (cmd === 'authorize_reference_images') return { paths: args.imagePaths, warnings: [] };
                if (cmd === 'release_face_processing') return;
                if (cmd === 'cancel_image_search' || cmd === 'cancel_face_operation') { window.mock.cancel = true; return true; }
                if (cmd === 'process_face_image') {
                    if (window.mock.fail) throw 'Không đọc được model YuNet';
                    return { id: 'query-face', source_path: args.path, image_sha256: 'query-hash', preview_path: args.path, width: 600, height: 450, config: args.config, elapsed_ms: 12,
                        faces: Array.from({ length: window.mock.faceCount }, (_, i) => ({ id: `face-${i + 1}`, index: i + 1, confidence: .95, bbox: [20, 20, 80, 80], landmarks: [], aligned_path: `C:/cache/aligned-${i}.png`, thumbnail_path: `C:/cache/face-${i}.png`, embedding_ready: false, excluded: false, error: null })) };
                }
                if (cmd === 'scan_face_library') return { ...folder, config: args.config };
                if (cmd === 'search_face_library') {
                    return { scan_id: folder.scan_id, query_id: args.query.processing_id, query_face_ids: args.query.face_ids.length ? args.query.face_ids : ['face-1', 'face-2'], threshold: args.threshold, exclude_query_image: args.excludeQueryImage, compared_faces: 60, elapsed_ms: 9,
                        images: [{ source_path: 'C:/photos/Travel/portrait.jpg', preview_path: 'C:/photos/Travel/portrait.jpg', width: 600, height: 450, score: .87, hits: [{ query_face_id: args.query.face_ids[0] || 'face-1', score: .87, face: { id: 'library-face', face_index: 1, bbox: [10, 10, 50, 50], thumbnail_path: 'C:/cache/face.png' } }] }] };
                }
                if (cmd === 'retrieve_reference_images') {
                    window.mock.cancel = false;
                    if (window.mock.slow) await new Promise(resolve => setTimeout(resolve, 600));
                    if (window.mock.cancel) throw { code: 'cancelled', message: 'Đã hủy' };
                    if (window.mock.fail) throw { code: 'search_failed', message: 'Không đọc được model DINOv2' };
                    const results = window.mock.empty ? [] : ['mountain', 'lake', 'forest', 'valley', 'summit', 'river'].map((name, i) => ({ rank: i + 1, image_path: `C:/photos/Travel/${name}.jpg`, file_name: `${name}.jpg`, similarity: .94 - i * .03, is_exact_duplicate: false }));
                    return { query_image: args.request.query_images[0], query_width: 600, query_height: 450, directory: info.directory, total_indexed: 48, total_candidates: 47, total_matches: results.length, returned_results: results.length, threshold: args.request.options.threshold, limit: args.request.options.limit, query_cache_hit: true, elapsed_ms: 32, results, warnings: [] };
                }
                throw new Error(`Unexpected command ${cmd}`);
            },
        };
    });
    await page.goto(process.env.SMOKE_URL || 'http://127.0.0.1:1422');
    const workspace = page.locator('.search-workspace');
    const visual = workspace.locator('.retrieval-page');
    const face = workspace.locator('.face-search');
    const search = () => workspace.getByRole('button', { name: 'Tìm kiếm', exact: true }).filter({ visible: true });
    const count = cmd => page.evaluate(cmd => window.mock.calls.filter(call => call.cmd === cmd).length, cmd);
    const set = values => page.evaluate(values => Object.assign(window.mock, values), values);
    await workspace.getByRole('heading', { name: 'Tìm kiếm bằng ảnh', exact: true }).waitFor();
    await page.waitForFunction(() => !document.querySelector('main > div[inert]'));
    assert.equal(await search().isDisabled(), true);
    assert.equal(await count('process_face_image'), 0);
    await page.screenshot({ path: `${output}/empty.png`, fullPage: true });
    await workspace.getByRole('button', { name: 'Chọn ảnh mẫu', exact: true }).click();
    await workspace.getByText('600 × 450', { exact: true }).waitFor();
    assert.equal(await count('retrieve_reference_images'), 0, 'Choosing a reference must not search');
    assert.equal(await count('process_face_image'), 0, 'Visual import must not detect faces');
    await search().click();
    await visual.getByRole('heading', { name: '6 ảnh tìm được' }).waitFor();
    assert.equal(await count('process_face_image'), 0);
    await page.screenshot({ path: `${output}/visual-results.png`, fullPage: true });
    await visual.getByRole('button', { name: 'Xem ảnh lake.jpg' }).click();
    await visual.getByRole('dialog').waitFor();
    await visual.getByRole('button', { name: 'Đóng ảnh' }).click();
    await visual.locator('.search-settings > summary').click();
    await visual.getByText('Tùy chọn nâng cao', { exact: true }).click();
    await visual.getByLabel('Phạm vi so sánh', { exact: true }).selectOption('multi_scale');
    await search().click();
    await visual.getByRole('heading', { name: '6 ảnh tìm được' }).waitFor();
    assert.equal(await page.evaluate(() => window.mock.calls.filter(c => c.cmd === 'retrieve_reference_images').at(-1).args.request.fusion.multiscale.upper_region), true);
    await visual.getByLabel('Phạm vi so sánh', { exact: true }).selectOption('standard');
    await visual.locator('.search-settings > summary').click();
    await visual.getByRole('button', { name: 'Thêm lake.jpg vào ảnh mẫu' }).click();
    assert.equal(await visual.locator('.thumbnail-card').count(), 0);
    await workspace.getByText('Dùng nhiều ảnh mẫu', { exact: false }).click();
    assert.equal(await workspace.locator('.search-reference-list > div').count(), 2, 'Result actions update the common reference list');
    await workspace.getByRole('button', { name: 'Bỏ ảnh mẫu 2', exact: true }).click();
    await workspace.getByText('Dùng nhiều ảnh mẫu', { exact: true }).click();
    await search().click();
    await visual.getByRole('heading', { name: '6 ảnh tìm được' }).waitFor();
    await workspace.getByRole('button', { name: 'Khuôn mặt Tìm ảnh có mặt tương đồng' }).click();
    await page.waitForFunction(() => !document.querySelector('.search-mode-card').disabled);
    assert.equal(await count('process_face_image'), 0, 'Changing mode must not detect reference faces');
    await search().click();
    await face.getByRole('heading', { name: 'Khuôn mặt trong ảnh mẫu' }).waitFor();
    assert.equal(await count('search_face_library'), 0, 'Multiple faces must pause for user choice');
    await face.getByRole('button', { name: 'Mặt #2', exact: true }).click();
    await search().click();
    await face.getByRole('heading', { name: '1 ảnh phù hợp' }).waitFor();
    assert.deepEqual(await page.evaluate(() => window.mock.calls.find(c => c.cmd === 'search_face_library').args.query.face_ids), ['face-2']);
    assert.equal(await count('process_face_image'), 1);
    await page.screenshot({ path: `${output}/face-results.png`, fullPage: true });
    await workspace.getByRole('button', { name: 'Ảnh tương đồng Hình dáng, màu sắc và bố cục' }).click();
    assert.equal(await visual.locator('.thumbnail-card').count(), 6, 'Changing mode preserves visual results');
    await workspace.getByText('Dùng nhiều ảnh mẫu', { exact: true }).click();
    await set({ selection: ['C:/samples/other.jpg'] });
    await workspace.getByRole('button', { name: 'Thêm ảnh mẫu', exact: true }).click();
    assert.equal(await workspace.getByRole('button', { name: 'Khuôn mặt Tìm ảnh có mặt tương đồng' }).isDisabled(), true);
    assert.equal(await visual.locator('.thumbnail-card').count(), 0, 'Adding a reference clears stale results');
    await search().click();
    await visual.getByRole('heading', { name: '6 ảnh tìm được' }).waitFor();
    assert.equal(await page.evaluate(() => window.mock.calls.filter(c => c.cmd === 'retrieve_reference_images').at(-1).args.request.query_images.length), 2);
    await workspace.getByRole('button', { name: 'Bỏ ảnh mẫu 2', exact: true }).click();
    await set({ selection: 'C:/samples/no-face.jpg', faceCount: 0 });
    await workspace.getByRole('button', { name: 'Đổi ảnh mẫu', exact: true }).click();
    await workspace.getByRole('button', { name: 'Khuôn mặt Tìm ảnh có mặt tương đồng' }).click();
    await search().click();
    await face.getByText(/Không có mặt hợp lệ trong ảnh mẫu/).waitFor();
    assert.equal(await count('search_face_library'), 1, 'No-face reference must not run face search');
    assert.equal(await search().isDisabled(), true);
    await set({ selection: 'C:/samples/single-face.jpg', faceCount: 1 });
    await workspace.getByRole('button', { name: 'Đổi ảnh mẫu', exact: true }).click();
    await search().click();
    await face.getByRole('heading', { name: '1 ảnh phù hợp' }).waitFor();
    assert.equal(await count('search_face_library'), 2, 'One face proceeds after explicit Search');
    await workspace.getByRole('button', { name: 'Ảnh tương đồng Hình dáng, màu sắc và bố cục' }).click();
    await set({ slow: true });
    await search().click();
    assert.equal(await workspace.getByRole('button', { name: 'Đổi ảnh mẫu', exact: true }).isDisabled(), true);
    assert.equal(await workspace.getByRole('button', { name: 'Khuôn mặt Tìm ảnh có mặt tương đồng' }).isDisabled(), true);
    await visual.getByRole('button', { name: 'Hủy tìm kiếm', exact: true }).click();
    await visual.getByText('Đã hủy tìm kiếm. Bạn có thể đổi ảnh mẫu hoặc tìm lại.').waitFor();
    assert.equal(await visual.locator('.thumbnail-card').count(), 0);
    await set({ slow: false, fail: true });
    await search().click();
    await visual.getByRole('alert').filter({ hasText: 'Không đọc được model' }).waitFor();
    await set({ fail: false, empty: true });
    await search().click();
    await visual.getByRole('heading', { name: 'Chưa tìm thấy ảnh phù hợp' }).waitFor();
    await set({ empty: false });
    await search().click();
    await visual.getByRole('heading', { name: '6 ảnh tìm được' }).waitFor();
    for (const width of [1440, 1024, 768, 640, 390]) {
        await page.setViewportSize({ width, height: 950 });
        assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), true, `No overflow at ${width}px`);
    }
    await page.setViewportSize({ width: 640, height: 1000 });
    await page.screenshot({ path: `${output}/mobile.png`, fullPage: true });
    await page.setViewportSize({ width: 1440, height: 1000 });
    await workspace.getByRole('button', { name: 'Quản lý thư viện' }).click();
    await page.getByRole('heading', { name: 'Quản lý thư viện ảnh' }).waitFor();
    await page.getByRole('button', { name: 'Cập nhật thư viện', exact: true }).click();
    await page.getByText(/Đã lưu 48 ảnh/).waitFor();
    assert.equal(await visual.locator('.thumbnail-card').count(), 0, 'Library updates clear results');
    assert.equal(await workspace.locator('.search-source-caption strong').innerText(), 'single-face.jpg', 'Library updates preserve the chosen input');
    await page.getByRole('button', { name: 'Thu gọn', exact: true }).click();
    await page.getByRole('navigation').getByRole('button', { name: 'So sánh ảnh', exact: true }).click();
    await page.getByRole('navigation').getByRole('button', { name: 'Tìm kiếm bằng ảnh', exact: true }).click();
    assert.equal(await workspace.locator('.search-source-caption strong').innerText(), 'single-face.jpg');
    await page.goto(`${process.env.SMOKE_URL || 'http://127.0.0.1:1422'}?empty-library`);
    await workspace.getByRole('button', { name: 'Chọn ảnh mẫu', exact: true }).click();
    await workspace.getByText('600 × 450', { exact: true }).waitFor();
    assert.equal(await search().isDisabled(), true, 'No visual search without a library');
    await workspace.getByRole('button', { name: 'Khuôn mặt Tìm ảnh có mặt tương đồng' }).click();
    await page.waitForFunction(() => !document.querySelector('.search-mode-card').disabled);
    assert.equal(await search().isDisabled(), true, 'No face search without a library');
    await workspace.getByRole('button', { name: 'Chọn thư viện', exact: true }).click();
    await page.getByRole('button', { name: 'Chọn và quét thư mục', exact: true }).click();
    await page.getByText(/Đã lưu 48 ảnh/).waitFor();
    await page.getByRole('button', { name: 'Thu gọn', exact: true }).click();
    assert.equal(await workspace.locator('.search-source-caption strong').innerText(), 'mountain.jpg');
    await search().click();
    await face.getByRole('heading', { name: 'Khuôn mặt trong ảnh mẫu' }).waitFor();
    assert.deepEqual(errors, []);
    console.log('PASS: manual Visual/Face flow, selection, multi-reference, no-face, cancellation, errors, library refresh and responsive layouts. Mock IPC only.');
} finally { await browser.close(); }
