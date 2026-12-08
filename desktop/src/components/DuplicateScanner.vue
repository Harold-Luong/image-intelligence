<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue';
import { Channel, convertFileSrc, invoke } from '@tauri-apps/api/core';
import type { CollectionInfo } from '../library';
import AppIcon from './AppIcon.vue';
import ImagePreview from './ImagePreview.vue';

interface DuplicateFile {
    path: string; size: number; content_hash: string;
    width: number | null; height: number | null; format: string | null; sharpness: number | null;
}
interface DuplicateGroup {
    hash: string; files: DuplicateFile[]; kind: 'exact' | 'visual'; minimum_similarity: number | null;
    recommended_path: string; recommendation_reason: string;
}
interface DuplicateReport {
    scan_id: number; scanned: number; failed: number; elapsed_ms: number;
    groups: DuplicateGroup[]; errors: string[];
}
interface DuplicateProgress { processed: number; total: number; phase: 'reading' | 'matching' | 'complete' }
interface RecycleFailure { path: string; message: string }
interface RecycleOutcome { removed: string[]; failures: RecycleFailure[]; report: DuplicateReport }
interface Confirmation { scanId: number; hash: string; kind: DuplicateGroup['kind']; keep: DuplicateFile; remove: DuplicateFile[] }

const props = defineProps<{ collection: CollectionInfo | null; collectionVersion: number }>();
const emit = defineEmits<{ 'busy-change': [busy: boolean]; 'library-changed': [] }>();
const directory = computed(() => props.collection?.directory || '');
const result = ref<DuplicateReport | null>(null);
const keepers = ref<Record<string, string>>({});
const scanning = ref(false);
const recycling = ref(false);
const busy = computed(() => scanning.value || recycling.value);
const progress = ref<DuplicateProgress>({ processed: 0, total: 0, phase: 'reading' });
const error = ref('');
const notice = ref('');
const failures = ref<RecycleFailure[]>([]);
const requiresRescan = ref(false);
const previewPath = ref('');
const confirmation = ref<Confirmation | null>(null);
const confirmDialog = ref<HTMLDialogElement>();
const extraFiles = computed(() => result.value?.groups.reduce((sum, group) => sum + group.files.length - 1, 0) ?? 0);
const extraBytes = computed(() => result.value?.groups.reduce((sum, group) => sum + group.files
    .filter(file => file.path !== keepers.value[group.hash]).reduce((bytes, file) => bytes + file.size, 0), 0) ?? 0);
watch(busy, (value) => emit('busy-change', value), { flush: 'sync' });
watch(() => props.collectionVersion, () => {
    result.value = null; keepers.value = {}; previewPath.value = '';
    error.value = ''; requiresRescan.value = false;
    confirmation.value = null; confirmDialog.value?.close();
});
let lastDirectory = '';
watch(() => props.collection, value => {
    if (value && value.directory !== lastDirectory) {
        lastDirectory = value.directory;
        notice.value = ''; failures.value = [];
    }
}, { immediate: true });

function fileName(path: string) { return path.split(/[\\/]/).filter(Boolean).pop() || path; }
function formatBytes(bytes: number) {
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 ** 2) return `${(bytes / 1024).toFixed(1)} KB`;
    if (bytes < 1024 ** 3) return `${(bytes / 1024 ** 2).toFixed(1)} MB`;
    return `${(bytes / 1024 ** 3).toFixed(2)} GB`;
}
function applyReport(report: DuplicateReport) {
    result.value = report;
    keepers.value = Object.fromEntries(report.groups.map(group => [group.hash,
        group.files.some(file => file.path === keepers.value[group.hash])
            ? keepers.value[group.hash]! : group.recommended_path]));
}
async function scan() {
    if (!directory.value || busy.value) return;
    scanning.value = true;
    result.value = null;
    keepers.value = {};
    error.value = ''; notice.value = ''; failures.value = [];
    progress.value = { processed: 0, total: 0, phase: 'reading' };
    try {
        const onProgress = new Channel<DuplicateProgress>();
        onProgress.onmessage = message => { progress.value = message; };
        applyReport(await invoke<DuplicateReport>('scan_duplicate_images', {
            onProgress,
        }));
        requiresRescan.value = false;
    } catch (e) { error.value = String(e); }
    finally { scanning.value = false; }
}
async function requestCleanup(group: DuplicateGroup) {
    if (busy.value || requiresRescan.value || !result.value) return;
    const keep = group.files.find(file => file.path === keepers.value[group.hash]);
    if (!keep || group.files.length < 2) return;
    confirmation.value = {
        scanId: result.value.scan_id, hash: group.hash, kind: group.kind, keep: { ...keep },
        remove: group.files.filter(file => file.path !== keep.path).map(file => ({ ...file })),
    };
    await nextTick();
    confirmDialog.value?.showModal();
}
function cancelConfirmation(event?: Event) {
    if (recycling.value) { event?.preventDefault(); return; }
    confirmDialog.value?.close();
}
async function confirmCleanup() {
    if (busy.value || !confirmation.value) return;
    const plan = confirmation.value;
    recycling.value = true;
    error.value = ''; notice.value = ''; failures.value = [];
    try {
        const outcome = await invoke<RecycleOutcome>('recycle_duplicate_group', {
            scanId: plan.scanId, groupHash: plan.hash, keepPath: plan.keep.path,
        });
        applyReport(outcome.report);
        previewPath.value = '';
        failures.value = outcome.failures;
        notice.value = outcome.removed.length
            ? `${outcome.removed.length} tệp đã rời thư mục gốc. Bản bạn chọn vẫn được giữ lại. Có thể khôi phục các tệp đã chuyển từ Thùng rác của Windows.`
            : 'Chưa chuyển được tệp nào. Bản giữ lại vẫn được giữ nguyên; xem thông báo bên dưới.';
    } catch (e) {
        error.value = String(e);
        notice.value = `Không thể hoàn tất dọn ảnh: ${String(e)}. Thư mục dùng chung sẽ được cập nhật lại.`;
        requiresRescan.value = true;
    } finally {
        // Native operations can partially finish even if IPC fails. Drop old
        // similarity/compare state so missing paths cannot be used again.
        emit('library-changed');
        recycling.value = false;
        confirmDialog.value?.close();
        confirmation.value = null;
    }
}
</script>

<template>
    <section class="page duplicate-page" aria-labelledby="duplicate-heading">
        <div class="page-heading">
            <div><h1 id="duplicate-heading">Ảnh trùng lặp</h1>
                <p>Tìm các phiên bản của cùng một ảnh, ưu tiên giữ bản nét và có độ phân giải cao.</p></div>
            <span class="page-number">03 / ẢNH TRÙNG</span>
        </div>
        <div class="panel duplicate-source">
            <div class="duplicate-source-path"><AppIcon name="folder" :size="24" />
                <div><strong>{{ directory ? fileName(directory) : 'Chưa có thư mục dùng chung' }}</strong>
                    <p>{{ directory || 'Chọn và quét thư mục ảnh dùng chung ở phía trên.' }}</p></div></div>
            <div class="duplicate-source-actions">
                <button class="button primary" :disabled="!directory || busy" @click="scan">
                    <span v-if="scanning" class="spinner"></span><AppIcon v-else name="copy" :size="18" />
                    {{ scanning ? 'Đang kiểm tra…' : result ? 'Kiểm tra lại ảnh trùng' : 'Kiểm tra ảnh trùng' }}</button>
            </div>
        </div>
        <p class="duplicate-explanation">Kiểm tra các ảnh trong thư mục dùng chung: bản sao y hệt hoặc cùng ảnh khác độ phân giải, định dạng hay mức nén. Các phiên bản được đối chiếu bố cục, màu sắc và chi tiết trên toàn ảnh; cùng nhân vật hoặc cùng nền chưa đủ để ghép nhóm.</p>
        <p v-if="error" class="error-banner" role="alert">{{ error }}</p>
        <p v-if="notice" class="notice-banner" role="status">{{ notice }}</p>
        <p v-if="requiresRescan && result" class="pending-banner" role="status">Kết quả có thể đã thay đổi. Hãy quét lại ảnh trùng trước khi tiếp tục dọn.</p>
        <div v-if="failures.length" class="panel warnings" role="alert">
            <h2>{{ failures.length }} tệp cần kiểm tra</h2>
            <p v-for="failure in failures" :key="failure.path"><strong>{{ failure.path }}</strong><br />{{ failure.message }}</p>
        </div>
        <div v-if="scanning" class="panel progress-panel" role="status" aria-live="polite">
            <div class="card-heading"><strong><span class="spinner"></span> {{ progress.phase === 'matching' ? 'Đang đối chiếu các phiên bản ảnh' : 'Đang đọc ảnh và đo độ nét' }}</strong><span>{{ progress.processed }} / {{ progress.total }} {{ progress.phase === 'matching' ? 'nội dung ảnh' : 'ảnh' }}</span></div>
            <progress v-if="progress.total" :value="progress.processed" :max="progress.total" aria-label="Tiến độ tìm ảnh trùng" />
            <progress v-else aria-label="Đang tìm ảnh" />
        </div>
        <section v-if="!result && !scanning" class="panel duplicate-empty">
            <span class="empty-icon"><AppIcon name="copy" :size="32" /></span><h2>Chưa có kết quả kiểm tra</h2>
            <p>Dùng danh sách ảnh đã quét để kiểm tra các bản sao. Bạn sẽ chọn ảnh giữ lại và xem danh sách tệp trước khi xác nhận dọn.</p>
            <span class="badge"><AppIcon name="shield" :size="16" /> Không xóa vĩnh viễn</span>
        </section>
        <template v-if="result">
            <div class="stats-grid duplicate-stats">
                <article class="stat-card"><span>Ảnh đã kiểm tra</span><strong>{{ result.scanned }}</strong></article>
                <article class="stat-card"><span>Nhóm trùng còn lại</span><strong class="accent">{{ result.groups.length }}</strong></article>
                <article class="stat-card"><span>Bản sao có thể dọn</span><strong>{{ extraFiles }}</strong></article>
                <article class="stat-card"><span>Dung lượng bản sao</span><strong class="duplicate-size">{{ formatBytes(extraBytes) }}</strong></article>
            </div>
            <p class="duplicate-explanation">{{ result.failed }} ảnh không đọc được · {{ (result.elapsed_ms / 1000).toFixed(2) }} giây cho lần quét gần nhất. Chuyển vào Thùng rác chưa giải phóng ngay dung lượng ổ đĩa.</p>
            <section v-if="!result.groups.length" class="panel duplicate-empty" role="status">
                <AppIcon name="check" :size="32" /><h2>{{ result.scanned ? 'Không còn nhóm ảnh trùng trong kết quả' : 'Chưa có ảnh nào được kiểm tra' }}</h2>
                <p>{{ result.scanned ? 'Bạn có thể quét lại sau khi thêm hoặc thay đổi ảnh.' : 'Hãy chọn thư mục có ảnh JPG, PNG, WebP, BMP hoặc TIFF và kiểm tra các cảnh báo nếu có.' }}</p>
            </section>
            <p v-else class="duplicate-explanation">Đã chọn sẵn bản đề xuất giữ lại theo độ nét và độ phân giải. Chất lượng là ước lượng; ảnh phóng lớn hoặc làm nét nhân tạo có thể ảnh hưởng kết quả. Bạn có thể xem ảnh và đổi lựa chọn trước khi dọn.</p>
            <article v-for="(group, index) in result.groups" :key="group.hash" class="panel duplicate-group" :aria-label="`Nhóm trùng ${index + 1}`">
                <div class="group-heading"><div class="group-title"><AppIcon name="copy" :size="18" /><h2>Nhóm trùng {{ index + 1 }}</h2><span class="badge">{{ group.files.length }} bản</span></div>
                    <span :class="['badge', { success: group.kind === 'exact' }]" :title="group.kind === 'exact' ? `SHA-256: ${group.hash}` : 'Các phiên bản có nội dung hình ảnh rất gần nhau; cần xem lại trước khi dọn.'"><AppIcon name="check" :size="14" /> {{ group.kind === 'exact' ? 'Trùng file (SHA-256)' : 'Cùng ảnh · Khác phiên bản' }}</span></div>
                <p class="duplicate-explanation">{{ group.recommendation_reason }}<template v-if="group.minimum_similarity !== null"> Điểm cấu trúc thấp nhất khi quét: {{ group.minimum_similarity.toFixed(4) }}.</template></p>
                <fieldset :disabled="busy || requiresRescan" class="duplicate-files"><legend class="sr-only">Chọn một bản giữ lại trong nhóm {{ index + 1 }}</legend>
                    <div v-for="file in group.files" :key="file.path" :class="['duplicate-file', { keeper: keepers[group.hash] === file.path }]">
                        <input :id="`keep-${index}-${group.files.indexOf(file)}`" v-model="keepers[group.hash]" type="radio" :name="`keeper-${group.hash}`" :value="file.path" :aria-label="`Giữ lại ${file.path}`" />
                        <button class="duplicate-thumb" :aria-label="`Xem ảnh ${fileName(file.path)}`" @click="previewPath = file.path"><img :src="convertFileSrc(file.path)" :alt="fileName(file.path)" loading="lazy" /></button>
                        <label :for="`keep-${index}-${group.files.indexOf(file)}`" class="duplicate-file-info"><strong>{{ fileName(file.path) }}</strong><span>{{ file.path }}</span>
                            <span v-if="file.width && file.height">{{ file.width }} × {{ file.height }} · {{ file.format }} · Độ nét tương đối: {{ file.sharpness?.toFixed(2) }}</span>
                            <span v-else>Không có thông số chất lượng · Chỉ kiểm tra trùng file</span>
                            <span v-if="group.recommended_path === file.path">{{ group.kind === 'exact' ? 'Bản giữ mặc định · Chất lượng các bản như nhau' : 'Đề xuất giữ · Chất lượng ước lượng tốt nhất nhóm' }}</span>
                        </label>
                        <div class="duplicate-file-status"><span>{{ formatBytes(file.size) }}</span><strong>{{ keepers[group.hash] === file.path ? 'Giữ lại' : 'Bản trùng' }}</strong></div>
                    </div>
                </fieldset>
                <div class="duplicate-group-actions"><span>Giữ 1 bản · {{ group.files.length - 1 }} bản sẽ chuyển vào Thùng rác</span>
                    <button class="button danger" :disabled="busy || requiresRescan || !keepers[group.hash]" @click="requestCleanup(group)"><AppIcon name="trash" :size="17" />Dọn {{ group.files.length - 1 }} bản trùng</button></div>
            </article>
            <details v-if="result.errors.length" class="panel warnings"><summary>{{ result.errors.length }} cảnh báo khi quét</summary><p v-for="(message, index) in result.errors" :key="index">{{ message }}</p></details>
        </template>
        <ImagePreview :path="previewPath" @close="previewPath = ''" />
        <dialog ref="confirmDialog" class="cleanup-dialog" aria-labelledby="cleanup-title" @cancel="cancelConfirmation" @close="confirmation = null">
            <template v-if="confirmation">
                <p class="eyebrow">XÁC NHẬN DỌN BẢN TRÙNG</p><h2 id="cleanup-title">Chuyển {{ confirmation.remove.length }} tệp vào Thùng rác?</h2>
                <p>Ứng dụng sẽ kiểm tra lại nội dung các tệp trước khi chuyển. Nếu có tệp thay đổi, thao tác sẽ dừng hoặc báo lỗi.</p>
                <p v-if="confirmation.kind === 'visual'" class="field-note">Nhóm này gồm các phiên bản khác nhau của cùng ảnh, không phải các file giống hệt. Hãy kiểm tra chi tiết và bản giữ lại trước khi xác nhận.</p>
                <div class="cleanup-keep"><strong><AppIcon name="shield" :size="16" /> Bản được giữ lại</strong><span>{{ confirmation.keep.path }}</span></div>
                <h3>Sẽ chuyển vào Thùng rác</h3>
                <ul class="cleanup-file-list"><li v-for="file in confirmation.remove" :key="file.path"><span>{{ file.path }}</span><small>{{ formatBytes(file.size) }}</small></li></ul>
                <p class="field-note">Có thể khôi phục từ Thùng rác của Windows. Nếu ổ đĩa không hỗ trợ Thùng rác, ứng dụng sẽ báo lỗi, không chuyển sang xóa vĩnh viễn.</p>
                <div class="cleanup-actions"><button class="button secondary" :disabled="recycling" autofocus @click="cancelConfirmation()">Hủy</button>
                    <button class="button danger" :disabled="recycling" @click="confirmCleanup"><span v-if="recycling" class="spinner"></span><AppIcon v-else name="trash" :size="17" />{{ recycling ? 'Đang chuyển…' : `Chuyển ${confirmation.remove.length} tệp vào Thùng rác` }}</button></div>
            </template>
        </dialog>
    </section>
</template>

<style scoped>
.duplicate-group > .duplicate-explanation { margin: 16px 18px 4px; }
</style>
