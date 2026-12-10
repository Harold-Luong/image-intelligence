// Browser regression with mocked Tauri IPC; does not run models or modify user photos.
import assert from 'node:assert/strict';
import { mkdir } from 'node:fs/promises';
const { chromium } = await import(process.env.PLAYWRIGHT_MODULE || 'playwright');
const browser = await chromium.launch({ headless: true, channel: process.env.BROWSER_CHANNEL || 'msedge' });
try {
    const page = await browser.newPage({ viewport: { width: 1440, height: 1000 } });
    page.setDefaultTimeout(15000);
    const errors = [];
    page.on('pageerror', e => errors.push(String(e)));
    await page.addInitScript(() => {
        const config = { threshold: .6, multiscale: true, max_side: 1280, local_nms: .3, global_nms: .3 };
        const callbacks = new Map(); let callbackId = 0; let sequence = 0;
        window.mock = { calls: [], path: 'C:/photos/sample.jpg', delay: false, fail: false, empty: false, cancelled: false, strict: false };
        const svg = '<svg xmlns="http://www.w3.org/2000/svg" width="640" height="420"><rect width="640" height="420" fill="#344d4c"/><circle cx="210" cy="150" r="65" fill="#d5b39b"/><path d="M105 390 Q105 225 210 225 Q315 225 315 390" fill="#819c85"/><circle cx="430" cy="150" r="65" fill="#c4a28d"/><path d="M325 390 Q325 225 430 225 Q535 225 535 390" fill="#9b829b"/></svg>';
        const face = (id, index) => ({ id, index, face_index: index, confidence: .98, bbox: [index === 1 ? 145 : 365, 85, 130, 130], landmarks: [[180,130],[230,130],[210,155],[185,175],[225,175]], thumbnail_path: 'crop.jpg', aligned_path: 'aligned.jpg', excluded: false, error: null, embedding_ready: false, source_path: `C:/photos/person-${index}.jpg`, preview_path: 'preview.jpg', width: 640, height: 420, image_sha256: id });
        let folder = null;
        const makeFolder = args => ({ scan_id: ++sequence, directory: args.directory || 'C:/photos', config: args.config || config, threshold: args.threshold ?? .5, total_images: 2, processed_images: 2, failed_images: 0, failed_faces: 0, no_face_images: [], images_with_faces: 2, faces: [face('f1',1),face('f2',2)], groups: [{ id: 1, representative_id: 'f1', face_ids: ['f1','f2'], source_images: 2, minimum_similarity: .8, average_similarity: .8 }], excluded_ids: [], issues: [], scan_elapsed_ms: 20, grouping_elapsed_ms: 5 });
        window.__TAURI_INTERNALS__ = {
            metadata: { currentWindow: { label: 'main' }, currentWebview: { label: 'main' } },
            transformCallback: fn => { callbacks.set(++callbackId, fn); return callbackId; },
            unregisterCallback: id => callbacks.delete(id),
            convertFileSrc: () => `data:image/svg+xml,${encodeURIComponent(svg)}`,
            invoke: async (cmd, args = {}) => {
                window.mock.calls.push({ cmd, args });
                if (cmd === 'plugin:event|listen') return args.handler;
                if (cmd === 'plugin:event|unlisten') return;
                if (cmd === 'library_current') return { library: { id: 'lib', directory: 'C:/photos', total: 2, scan_id: 1, config: { mode: 'all', recursive: true, strict: false, face: config } }, collection: null, warnings: [] };
                if (cmd === 'library_history') return [];
                if (cmd === 'face_library_snapshot' || cmd === 'face_folder_snapshot') return null;
                if (cmd === 'face_cache_status') return { locations: 2, candidates: 2, detection_sets: 2, embeddings: 2, strict_verification: window.mock.strict, counters: { processed_hits: 1, candidate_hits: 1, embedding_hits: 1, yunet_inferences: 2, sface_inferences: 2, artifacts_written: 4 } };
                if (cmd === 'set_face_cache_verification') { window.mock.strict = args.strict; return; }
                if (cmd === 'plugin:dialog|open') return args.options.directory ? 'C:/photos' : window.mock.path;
                if (cmd === 'authorize_face_image') return args.path;
                if (cmd === 'cancel_face_operation') { window.mock.cancelled = true; return; }
                if (cmd === 'process_face_image') {
                    window.mock.cancelled = false;
                    if (window.mock.delay) await new Promise(resolve => setTimeout(resolve, 650));
                    if (window.mock.fail) throw new Error('Không đọc được ảnh mẫu thử');
                    const id = `r${++sequence}`;
                    return { id, source_path: args.path, preview_path: args.path, width: 640, height: 420, config: args.config, elapsed_ms: 25, faces: window.mock.empty ? [] : [face(`${id}-1`,1),face(`${id}-2`,2)] };
                }
                if (cmd === 'release_face_processing' || cmd === 'set_face_excluded') return;
                if (cmd === 'scan_face_library') return makeFolder(args);
                if (cmd === 'search_face_library') return { scan_id: args.scanId, query_id: args.query.processing_id, query_face_ids: args.query.face_ids.length ? args.query.face_ids : [`${args.query.processing_id}-1`,`${args.query.processing_id}-2`], threshold: args.threshold, exclude_query_image: args.excludeQueryImage, compared_faces: 2, elapsed_ms: 4, images: Array.from({ length: 25 }, (_, i) => ({ source_path: `C:/photos/result-${i+1}.jpg`, preview_path: 'preview.jpg', width: 640, height: 420, score: .82, hits: [{ face: face('f1',1), query_face_id: `${args.query.processing_id}-1`, score: .82 }] })) };
                if (cmd === 'compare_face_sets') return { pairs: args.a.face_ids.flatMap(a => args.b.face_ids.map(b => ({ a,b,score:.82 }))), elapsed_ms: 2 };
                if (cmd === 'scan_face_folder') { folder = makeFolder(args); return folder; }
                if (cmd === 'regroup_face_folder') { folder = { ...folder, threshold: args.threshold, excluded_ids: args.excludedIds, groups: [{ ...folder.groups[0], face_ids: ['f1','f2'].filter(id => !args.excludedIds.includes(id)) }] }; return folder; }
                throw new Error(`Unexpected command: ${cmd}`);
            },
        };
    });
    await page.goto(process.env.SMOKE_URL || 'http://localhost:1420');
    await page.getByRole('navigation').getByRole('button', { name: 'Khuôn mặt', exact: true }).click();
    const facePage = page.locator('.face-page');
    const search = page.locator('.face-search');
    const navigate = name => facePage.getByRole('tab', { name, exact: false }).click();
    const count = cmd => page.evaluate(cmd => window.mock.calls.filter(c => c.cmd === cmd).length, cmd);
    const last = cmd => page.evaluate(cmd => window.mock.calls.filter(c => c.cmd === cmd).at(-1)?.args, cmd);
    const set = values => page.evaluate(values => Object.assign(window.mock, values), values);
    const open = (scope, text) => scope.locator('summary').getByText(text, { exact: true }).click();
    await mkdir('output', { recursive: true });
    assert.equal(await search.getByRole('button', { name: 'Tìm ảnh', exact: true }).isDisabled(), true);
    await facePage.screenshot({ path: 'output/face-ui-search-empty.png' });
    await search.getByRole('button', { name: /Chọn ảnh có người/ }).click();
    await search.locator('.face-search-query-faces button').first().waitFor();
    assert.equal(await search.locator('.face-search-query-faces [aria-pressed=true]').count(), 2);
    await search.locator('.face-search-query-faces button').first().click();
    assert.equal(await search.locator('.face-search-query-faces [aria-pressed=true]').count(), 1);
    await search.getByRole('button', { name: 'Tìm ảnh', exact: true }).click();
    await search.locator('.face-search-result').first().waitFor();
    assert.equal(await count('scan_face_library'), 1);
    assert.equal((await last('search_face_library')).query.face_ids.length, 1);
    assert.equal(await search.locator('.face-search-result').count(), 24);
    await search.getByRole('button', { name: 'Trang sau' }).click();
    assert.equal(await search.locator('.face-search-result').count(), 1);
    await search.locator('.face-search-open').first().click();
    await search.getByRole('dialog').waitFor();
    await search.getByLabel('Hiện vị trí khuôn mặt phù hợp').check();
    assert.equal(await search.getByRole('dialog').locator('svg rect').count(), 1);
    await page.keyboard.press('Escape');
    await open(search, 'Điều chỉnh kết quả tìm kiếm');
    await search.locator('#face-search-threshold').fill('0.7');
    await search.getByLabel('Bỏ ảnh mẫu và các bản sao y hệt khỏi kết quả').check();
    await search.getByRole('button', { name: 'Chọn tất cả khuôn mặt' }).click();
    await search.getByRole('button', { name: 'Tìm ảnh', exact: true }).click();
    assert.equal(await count('scan_face_library'), 1, 'Filtering reuses the scanned library');
    assert.deepEqual((await last('search_face_library')).query.face_ids, []);
    assert.equal((await last('search_face_library')).threshold, .7);
    assert.equal((await last('search_face_library')).excludeQueryImage, true);
    await open(search, 'Điều chỉnh kết quả tìm kiếm');
    await facePage.screenshot({ path: 'output/face-ui-search-results.png' });
    await open(search, 'Quét lại thư viện và giới hạn xử lý');
    await search.getByRole('button', { name: 'Quét lại thư viện và tìm' }).click();
    assert.equal(await count('scan_face_library'), 2);

    // Cancellation releases the unused result and keeps the previous reference.
    await set({ delay: true });
    const releaseCount = await count('release_face_processing');
    await search.getByRole('button', { name: 'Đổi ảnh mẫu' }).click();
    await search.getByRole('button', { name: 'Hủy', exact: true }).click();
    await search.getByText('Đã hủy thay ảnh mẫu.', { exact: true }).waitFor();
    assert.equal(await count('release_face_processing'), releaseCount + 1);
    assert.equal(await count('cancel_face_operation'), 1);
    await set({ delay: false, fail: true });
    await search.getByRole('button', { name: 'Đổi ảnh mẫu' }).click();
    await search.getByRole('alert').waitFor();
    assert.equal(await search.locator('.face-search-query-faces button').count(), 2);
    await set({ fail: false });

    await navigate('Xem mặt trong ảnh');
    await facePage.getByRole('button', { name: 'Chọn ảnh', exact: true }).click();
    await facePage.getByRole('button', { name: 'Tìm khuôn mặt trong ảnh', exact: true }).click();
    await facePage.locator('.face-card-select').first().waitFor();
    assert.equal(await facePage.locator('.face-card-select').count(), 2);
    await open(facePage, 'Tùy chỉnh cách tìm mặt và hiển thị');
    await facePage.getByLabel('Vị trí mắt, mũi, khóe miệng').check();
    await facePage.getByLabel('Điểm xác định là mặt', { exact: true }).check();
    assert.equal(await facePage.locator('[data-face-slot=detect] circle').count(), 10);
    await facePage.getByLabel(/^Ảnh chi tiết/).selectOption('both');
    assert.equal(await facePage.locator('.face-card-images img').count(), 4);
    await facePage.getByRole('button', { name: 'So sánh với ảnh khác' }).click();
    const a = facePage.locator('[data-face-slot=a]');
    const b = facePage.locator('[data-face-slot=b]');
    await b.getByRole('button', { name: 'Chọn ảnh', exact: true }).click();
    await b.getByRole('button', { name: 'Tìm khuôn mặt trong ảnh', exact: true }).click();
    await b.locator('.face-card-select').first().waitFor();
    for (const [mode, expected] of [['selected',1],['one-all',2],['all',4]]) {
        await facePage.getByLabel(/^Phạm vi/).selectOption(mode);
        await facePage.getByRole('button', { name: 'So sánh khuôn mặt', exact: true }).click();
        await facePage.locator('.face-best').waitFor();
        const args = await last('compare_face_sets');
        assert.equal(args.a.face_ids.length * args.b.face_ids.length, expected);
    }
    await open(facePage, 'Xem bảng điểm của tất cả các cặp');
    assert.equal(await facePage.locator('.face-matrix td button').count(), 4);
    await facePage.locator('.face-matrix td button').last().click();
    await facePage.screenshot({ path: 'output/face-ui-compare.png' });
    await a.getByRole('button', { name: 'Loại khỏi so sánh' }).first().click();
    assert.equal((await last('set_face_excluded')).excluded, true);
    await a.getByRole('button', { name: 'Khôi phục', exact: true }).click();
    assert.equal((await last('set_face_excluded')).excluded, false);

    await navigate('Ảnh đã phân tích');
    assert.equal(await facePage.locator('.face-gallery-result').count(), 2);
    await facePage.getByLabel('Sắp xếp', { exact: true }).selectOption('index');
    await facePage.locator('.face-card-select').first().click();
    assert.equal(await facePage.locator('.face-detail').isVisible(), true);
    await facePage.getByRole('button', { name: 'Xóa kết quả', exact: true }).first().click();
    assert.equal(await facePage.locator('.face-gallery-result').count(), 1);

    await navigate('Nhóm ảnh theo người');
    const folder = page.locator('.face-folder');
    await folder.getByRole('button', { name: 'Nhóm ảnh', exact: true }).click();
    await folder.locator('.face-folder-group').waitFor();
    await folder.locator('#face-folder-threshold').fill('0.7');
    await folder.getByRole('button', { name: 'Cập nhật cách nhóm' }).click();
    assert.equal(await count('scan_face_folder'), 1, 'Regrouping must not rescan photos');
    assert.equal((await last('regroup_face_folder')).threshold, .7);
    await folder.getByRole('button', { name: 'Loại mặt này khỏi nhóm' }).first().click();
    assert.deepEqual((await last('regroup_face_folder')).excludedIds, ['f1']);
    await folder.locator('summary').filter({ hasText: 'khuôn mặt đã loại' }).click();
    await folder.getByRole('button', { name: 'Khôi phục và nhóm lại' }).click();
    assert.deepEqual((await last('regroup_face_folder')).excludedIds, []);
    await folder.locator('.face-folder-thumbnail').first().click();
    await folder.getByRole('dialog').waitFor();
    await folder.getByRole('button', { name: 'Đóng', exact: true }).click();
    await folder.getByLabel('Kiểu ảnh trong nhóm').selectOption('source');
    await folder.getByLabel('Lọc nhóm theo tên ảnh').fill('missing');
    assert.equal(await folder.locator('.face-folder-group').count(), 0);
    await folder.getByLabel('Lọc nhóm theo tên ảnh').fill('');
    await facePage.screenshot({ path: 'output/face-ui-folder.png' });

    await open(facePage, 'Dữ liệu đã lưu và kiểm tra tệp');
    await facePage.getByLabel('Kiểm tra kỹ nội dung tệp mỗi lần quét').check();
    assert.equal((await last('set_face_cache_verification')).strict, true);
    await open(facePage, 'Thống kê kỹ thuật về bộ nhớ đệm');
    await facePage.getByRole('button', { name: 'Cập nhật thống kê' }).click();
    assert.match(await facePage.locator('.face-cache-settings').innerText(), /Số lần chạy YuNet/);
    await open(facePage, 'Dữ liệu đã lưu và kiểm tra tệp');
    await navigate('Tìm ảnh của một người');
    assert.equal(await search.locator('.face-search-result').count(), 24, 'Switching tasks preserves results');
    await page.getByRole('tab', { name: /Tìm ảnh của một người/ }).press('End');
    assert.equal(await page.getByRole('tab', { name: /Ảnh đã phân tích/ }).getAttribute('aria-selected'), 'true');
    await page.keyboard.press('Home');
    for (const width of [1280, 800]) {
        await page.setViewportSize({ width, height: 900 });
        assert.equal(await page.evaluate(() => document.documentElement.scrollWidth > innerWidth), false, `No horizontal overflow at ${width}px`);
        await facePage.screenshot({ path: `output/face-ui-${width}.png` });
    }
    await set({ empty: true });
    await search.getByRole('button', { name: 'Đổi ảnh mẫu' }).click();
    await search.getByText(/Không có mặt hợp lệ trong ảnh mẫu/).waitFor();
    assert.equal(await search.getByRole('button', { name: 'Tìm ảnh', exact: true }).isDisabled(), true);
    assert.deepEqual(errors, []);
    console.log('PASS: search, selection, reuse, rescan, pagination, preview, cancel/error/empty, detect, overlays, comparison modes, exclude/restore, session gallery, grouping, cache, keyboard navigation, responsive layout. Mocked IPC only.');
} finally { await browser.close(); }
