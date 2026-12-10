<script setup lang="ts">
import { computed, onMounted, reactive, ref } from 'vue';
import { Channel, invoke } from '@tauri-apps/api/core';
import { open } from '@tauri-apps/plugin-dialog';
import AppIcon from './AppIcon.vue';
import type { CollectionInfo } from '../library';
import { defaultFaceConfig, type FaceConfig } from '../faces';
interface Config {
    mode: string;
    recursive: boolean;
    strict: boolean;
    face: FaceConfig;
}
interface Library {
    id: string;
    directory: string;
    scan_id: number;
    total: number;
    config: Config;
}
interface Job {
    id: number;
    library_id: string;
    directory: string;
    state: string;
    config: Config;
    total: number;
    processed: number;
    failed: number;
    created_ms: number;
    updated_ms: number;
    error: string;
}
interface Current {
    library: Library | null;
    collection: CollectionInfo | null;
    warnings: string[];
}
interface Item {
    path: string;
    visual: string;
    detection: string;
    embedding: string;
    error: string;
}
interface Storage {
    database_bytes: number;
    aligned_bytes: number;
    thumbnail_bytes: number;
    visual_vectors: number;
    face_vectors: number;
    candidate_sets: number;
    detection_sets: number;
    models: { name: string; available: boolean; bytes: number }[];
}
const props = defineProps<{ busy: boolean }>();
const emit = defineEmits<{ current: [value: Current]; 'busy-change': [value: boolean]; changed: [] }>();
const config = reactive<Config>({ mode: 'all', recursive: true, strict: false, face: defaultFaceConfig() });
const current = ref<Current>({ library: null, collection: null, warnings: [] });
const expanded = ref(false);
const running = ref(false);
const job = ref<Job | null>(null);
const history = ref<Job[]>([]);
const error = ref('');
const notice = ref('');
const controlPending = ref(false);
const storage = ref<Storage | null>(null);
const maintenance = ref('');
const fileScan = ref<number | null>(null);
const files = ref<Item[]>([]);
const failuresOnly = ref(false);
const after = ref('');
const filePages = ref<string[]>([]);
const disabled = computed(() => props.busy || running.value);
const labels: Record<string, string> = {
    pending: 'Đang chuẩn bị',
    discovering: 'Đang tìm ảnh',
    running: 'Đang phân tích',
    paused: 'Đã tạm dừng',
    cancelled: 'Đã hủy',
    interrupted: 'Bị gián đoạn',
    completed: 'Hoàn tất',
    failed: 'Lỗi',
    complete: 'Xong',
    skipped: 'Không chọn',
};
const stage = (value: string) => labels[value] || value;
const mb = (value: number) => `${(value / 1048576).toFixed(1)} MB`;
function busy(value: boolean) {
    running.value = value;
    emit('busy-change', value);
}
function apply(value: Current) {
    current.value = value;
    emit('current', value);
}
async function loadHistory(more = false) {
    const values = await invoke<Job[]>('library_history', {
        before: more ? history.value[history.value.length - 1]?.id : null,
    });
    history.value = more ? [...history.value, ...values] : values;
}
onMounted(async () => {
    busy(true);
    try {
        const value = await invoke<Current>('library_current');
        apply(value);
        if (value.library) Object.assign(config, value.library.config);
        await loadHistory();
    } catch (e) {
        error.value = String(e);
    } finally {
        busy(false);
    }
});
async function index(action: string, directory: string | null = null, jobId: number | null = null) {
    if (disabled.value) return;
    busy(true);
    error.value = '';
    notice.value = '';
    job.value = null;
    controlPending.value = false;
    const onProgress = new Channel<Job>();
    onProgress.onmessage = (value) => {
        job.value = value;
    };
    try {
        const result = await invoke<{
            job: Job;
            current: Current;
            visual_inferences: number;
            visual_hits: number;
            face_counters: { yunet_inferences: number; sface_inferences: number };
        }>('library_index', { action, directory, config: JSON.parse(JSON.stringify(config)), jobId, onProgress });
        job.value = result.job;
        if (result.job.state === 'completed') {
            apply(result.current);
            notice.value = `Đã lưu ${result.job.total} ảnh; ${result.job.failed} ảnh có công đoạn lỗi. Mở chi tiết để thử lại.`;
            emit('changed');
        } else notice.value = `${stage(result.job.state)}. Dữ liệu đã xử lý được giữ để tiếp tục.`;
        if (result.job.error) error.value = result.job.error;
        await loadHistory();
    } catch (e) {
        error.value = String(e);
    } finally {
        busy(false);
        controlPending.value = false;
    }
}
async function choose() {
    if (disabled.value) return;
    try {
        const path = await open({ directory: true, multiple: false, recursive: true });
        if (typeof path === 'string') await index('start', path);
    } catch (e) {
        error.value = String(e);
    }
}
async function refresh() {
    if (current.value.library) await index('start', current.value.library.directory);
}
defineExpose({ refresh });
async function control(action: string) {
    if (!job.value || controlPending.value) return;
    controlPending.value = true;
    try {
        await invoke('library_control', { jobId: job.value.id, action });
        notice.value = 'Đang chờ công đoạn hiện tại kết thúc…';
    } catch (e) {
        error.value = String(e);
        controlPending.value = false;
    }
}
async function showFiles(scan: number, cursor = '') {
    try {
        files.value = await invoke<Item[]>('library_files', {
            scanId: scan,
            after: cursor,
            failuresOnly: failuresOnly.value,
        });
        fileScan.value = scan;
        after.value = cursor;
    } catch (e) {
        error.value = String(e);
    }
}
function inspect(scan: number) {
    filePages.value = [];
    void showFiles(scan);
}
async function nextFiles() {
    if (fileScan.value && files.value.length) {
        filePages.value.push(after.value);
        await showFiles(fileScan.value, files.value[files.value.length - 1]!.path);
    }
}
async function previousFiles() {
    if (fileScan.value) await showFiles(fileScan.value, filePages.value.pop() || '');
}
async function loadStorage() {
    try {
        storage.value = await invoke<Storage>('library_storage');
    } catch (e) {
        error.value = String(e);
    }
}
async function maintain() {
    if (disabled.value || !maintenance.value) return;
    busy(true);
    error.value = '';
    try {
        const removed = await invoke<number>('library_maintain', { action: maintenance.value, confirmed: true });
        maintenance.value = '';
        notice.value = `Đã cập nhật cache (${removed} tệp mồ côi được dọn). Cập nhật thư viện để tạo lại dữ liệu cần thiết.`;
        apply(await invoke<Current>('library_current'));
        emit('changed');
        await loadStorage();
    } catch (e) {
        error.value = String(e);
    } finally {
        busy(false);
    }
}
</script>

<template>
    <section class="shared-library" aria-labelledby="library-heading" :aria-busy="running">
        <div class="panel library-compact-bar">
            <AppIcon name="folder" :size="20" />
            <div class="library-compact-description">
                <h2 id="library-heading">
                    Thư viện ảnh dùng chung
                    <span v-if="current.library" class="library-count">· {{ current.library.total }} ảnh</span>
                </h2>
                <p :title="current.library?.directory">
                    {{ current.library?.directory || (running ? 'Đang mở thư viện…' : 'Chưa chọn thư mục ảnh') }}
                </p>
            </div>
            <button v-if="!current.library && !expanded" class="button primary" :disabled="disabled" @click="choose">
                Chọn và quét thư mục
            </button>
            <button
                class="button secondary library-toggle"
                :aria-expanded="expanded"
                aria-controls="library-management"
                @click="expanded = !expanded"
            >
                {{ expanded ? 'Thu gọn' : 'Quản lý thư viện' }}
                <AppIcon :name="expanded ? 'close' : 'expand'" :size="16" />
            </button>
        </div>
        <div v-if="job && (running || expanded || job.state !== 'completed')" class="notice-banner" role="status">
            {{ stage(job.state) }} · {{ job.processed }} / {{ job.total }} ảnh · {{ job.failed }} lỗi
            <progress v-if="job.total" :value="job.processed" :max="job.total" aria-label="Tiến độ thư viện" />
            <div v-if="running">
                <button class="button secondary" :disabled="controlPending" @click="control('pause')">Tạm dừng</button>
                <button class="button secondary" :disabled="controlPending" @click="control('cancel')">
                    Hủy lượt quét
                </button>
            </div>
        </div>
        <p v-if="notice && (expanded || running)" class="notice-banner" role="status">{{ notice }}</p>
        <p v-if="error" class="error-banner" role="alert">{{ error }}</p>
        <p v-for="warning in current.warnings" :key="warning" class="error-banner">{{ warning }}</p>
        <p v-if="!expanded && job?.state === 'completed' && job.failed" class="notice-banner" role="status">
            {{ job.failed }} ảnh có công đoạn lỗi. Mở Quản lý thư viện → Lịch sử để xem và thử lại.
        </p>
        <div id="library-management" v-show="expanded" class="library-management">
            <div class="panel">
                <h3>Thư mục và tùy chọn phân tích</h3>
                <p class="selected-path">
                    {{
                        current.library?.directory ||
                        'Chọn thư mục để lưu thư viện và dùng lại qua các lần mở ứng dụng.'
                    }}
                </p>
                <p v-if="current.library" class="field-note">
                    {{ current.library.total }} ảnh đã lưu · {{ current.collection?.indexed_images ?? 0 }} ảnh sẵn sàng
                    cho tìm kiếm thị giác.
                </p>
                <p v-if="current.library && current.library.total > 500" class="notice-banner">
                    Thư viện lớn đã được lưu và có thể xem từng trang bên dưới. Tìm kiếm/nhóm hiện tại vẫn giới hạn 500
                    ảnh và 2.000 mặt; chọn thư mục nhỏ hơn để dùng các màn này.
                </p>
                <div class="shared-library-actions">
                    <button class="button primary" :disabled="disabled" @click="choose">
                        {{ current.library ? 'Đổi thư viện' : 'Chọn và quét thư mục' }}
                    </button>
                    <button v-if="current.library" class="button secondary" :disabled="disabled" @click="refresh">
                        Cập nhật thư viện
                    </button>
                    <button
                        v-if="current.library"
                        class="button secondary"
                        :disabled="disabled"
                        @click="inspect(current.library.scan_id)"
                    >
                        Xem danh sách ảnh
                    </button>
                </div>
                <details>
                    <summary>Tùy chọn phân tích</summary>
                    <label
                        >Phân tích
                        <select v-model="config.mode" :disabled="disabled">
                            <option value="all">Ảnh và khuôn mặt</option>
                            <option value="visual">Chỉ nội dung ảnh</option>
                            <option value="faces">Chỉ khuôn mặt</option>
                        </select></label
                    >
                    <label
                        ><input v-model="config.recursive" type="checkbox" :disabled="disabled" /> Bao gồm thư mục
                        con</label
                    >
                    <label
                        ><input v-model="config.strict" type="checkbox" :disabled="disabled" /> Kiểm tra lại nội dung
                        file (SHA-256)</label
                    >
                    <p class="field-note">
                        Mặc định dùng kích thước và thời gian sửa. Bật SHA-256 nếu file có thể thay đổi mà vẫn giữ hai
                        thuộc tính này. Cấu hình được lưu cùng lượt quét.
                    </p>
                    <label
                        >Ngưỡng phát hiện mặt
                        <input
                            v-model.number="config.face.threshold"
                            type="number"
                            min="0.3"
                            max="0.95"
                            step="0.05"
                            :disabled="disabled"
                    /></label>
                    <label
                        ><input v-model="config.face.multiscale" type="checkbox" :disabled="disabled" /> Phát hiện nhiều
                        độ phân giải</label
                    >
                    <label
                        >Cạnh tối đa
                        <input
                            v-model.number="config.face.max_side"
                            type="number"
                            min="32"
                            max="4096"
                            :disabled="disabled"
                    /></label>
                </details>
            </div>
            <details class="panel">
                <summary>Dung lượng và quản lý cache</summary>
                <button class="button secondary" :disabled="disabled" @click="loadStorage">Xem thống kê</button>
                <template v-if="storage">
                    <p>
                        {{ storage.visual_vectors }} vector ảnh · {{ storage.face_vectors }} vector mặt ·
                        {{ storage.detection_sets }} kết quả phát hiện · {{ storage.candidate_sets }} tập ứng viên
                    </p>
                    <p>
                        Database: {{ mb(storage.database_bytes) }} · Ảnh căn chỉnh: {{ mb(storage.aligned_bytes) }} ·
                        Thumbnail: {{ mb(storage.thumbnail_bytes) }}
                    </p>
                    <p v-for="model in storage.models" :key="model.name">
                        {{ model.name }}: {{ model.available ? mb(model.bytes) : 'Thiếu mô hình' }}
                    </p>
                </template>
                <select v-model="maintenance" :disabled="disabled" aria-label="Thao tác cache">
                    <option value="">Chọn thao tác</option>
                    <option value="dinov2">Xóa cache DINOv2</option>
                    <option value="yunet">Xóa cache YuNet</option>
                    <option value="sface">Xóa cache SFace</option>
                    <option value="orphans">Dọn ảnh cache mồ côi</option>
                </select>
                <div v-if="maintenance" class="notice-banner">
                    <p>
                        Thao tác này có thể cần phân tích lại khi cập nhật thư viện. Ảnh gốc và quyết định loại trừ của
                        bạn được giữ. Xóa YuNet sẽ xóa ứng viên/kết quả phát hiện; vector SFace vẫn được giữ để tái sử
                        dụng khi hình học còn tương thích.
                    </p>
                    <button class="button secondary" :disabled="disabled" @click="maintain">Xác nhận thực hiện</button>
                    <button class="button secondary" :disabled="disabled" @click="maintenance = ''">Bỏ qua</button>
                </div>
            </details>
            <details class="panel">
                <summary>Dung lượng và quản lý cache</summary>
                <button class="button secondary" :disabled="disabled" @click="loadStorage">Xem thống kê</button>
                <template v-if="storage">
                    <p>
                        {{ storage.visual_vectors }} vector ảnh · {{ storage.face_vectors }} vector mặt ·
                        {{ storage.detection_sets }} kết quả phát hiện · {{ storage.candidate_sets }} tập ứng viên
                    </p>
                    <p>
                        Database: {{ mb(storage.database_bytes) }} · Ảnh căn chỉnh: {{ mb(storage.aligned_bytes) }} ·
                        Thumbnail: {{ mb(storage.thumbnail_bytes) }}
                    </p>
                    <p v-for="model in storage.models" :key="model.name">
                        {{ model.name }}: {{ model.available ? mb(model.bytes) : 'Thiếu mô hình' }}
                    </p>
                </template>
                <select v-model="maintenance" :disabled="disabled" aria-label="Thao tác cache">
                    <option value="">Chọn thao tác</option>
                    <option value="dinov2">Xóa cache DINOv2</option>
                    <option value="yunet">Xóa cache YuNet</option>
                    <option value="sface">Xóa cache SFace</option>
                    <option value="orphans">Dọn ảnh cache mồ côi</option>
                </select>
                <div v-if="maintenance" class="notice-banner">
                    <p>
                        Thao tác này có thể cần phân tích lại khi cập nhật thư viện. Ảnh gốc và quyết định loại trừ của
                        bạn được giữ. Xóa YuNet sẽ xóa ứng viên/kết quả phát hiện; vector SFace vẫn được giữ để tái sử
                        dụng khi hình học còn tương thích.
                    </p>
                    <button class="button secondary" :disabled="disabled" @click="maintain">Xác nhận thực hiện</button>
                    <button class="button secondary" :disabled="disabled" @click="maintenance = ''">Bỏ qua</button>
                </div>
            </details>
            <details class="panel">
                <summary>Lịch sử và tiếp tục lượt quét</summary>
                <article v-for="entry in history" :key="entry.id" class="library-history-entry">
                    <p>
                        <strong>{{ stage(entry.state) }}</strong> · {{ new Date(entry.created_ms).toLocaleString() }} ·
                        {{ entry.processed }}/{{ entry.total }} ảnh · {{ entry.failed }} lỗi
                    </p>
                    <p class="selected-path">{{ entry.directory }}</p>
                    <p v-if="entry.error" class="error-banner">{{ entry.error }}</p>
                    <button
                        v-if="['paused', 'cancelled', 'interrupted', 'failed'].includes(entry.state)"
                        class="button secondary"
                        :disabled="disabled"
                        @click="index('resume', null, entry.id)"
                    >
                        Tiếp tục
                    </button>
                    <button
                        v-if="entry.state === 'completed' && entry.failed"
                        class="button secondary"
                        :disabled="disabled"
                        @click="index('retry', null, entry.id)"
                    >
                        Thử lại phần thiếu/lỗi
                    </button>
                    <button class="button secondary" :disabled="disabled" @click="inspect(entry.id)">Chi tiết</button>
                </article>
                <button
                    v-if="history.length >= 20"
                    class="button secondary"
                    :disabled="disabled"
                    @click="loadHistory(true).catch((e) => (error = String(e)))"
                >
                    Lịch sử cũ hơn
                </button>
            </details>
            <div v-if="fileScan !== null" class="panel">
                <h3>Ảnh trong lượt quét #{{ fileScan }}</h3>
                <label
                    ><input v-model="failuresOnly" type="checkbox" @change="inspect(fileScan!)" /> Chỉ hiển thị
                    lỗi</label
                >
                <div style="overflow-x: auto">
                    <table>
                        <thead>
                            <tr>
                                <th>Ảnh</th>
                                <th>Nội dung</th>
                                <th>Phát hiện mặt</th>
                                <th>Vector mặt</th>
                                <th>Lỗi</th>
                            </tr>
                        </thead>
                        <tbody>
                            <tr v-for="file in files" :key="file.path">
                                <td style="overflow-wrap: anywhere">{{ file.path }}</td>
                                <td>{{ stage(file.visual) }}</td>
                                <td>{{ stage(file.detection) }}</td>
                                <td>{{ stage(file.embedding) }}</td>
                                <td>{{ file.error }}</td>
                            </tr>
                        </tbody>
                    </table>
                </div>
                <p v-if="!files.length">Không có mục phù hợp.</p>
                <button class="button secondary" :disabled="!filePages.length" @click="previousFiles">
                    Trang trước
                </button>
                <button class="button secondary" :disabled="files.length < 100" @click="nextFiles">Trang sau</button>
            </div>
        </div>
    </section>
</template>

<style scoped>
.shared-library {
    display: grid;
    gap: 14px;
    min-width: 0;
}

.library-management {
    display: grid;
    gap: 14px;
    min-width: 0;
}

.panel.library-compact-bar {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 12px 16px;
}

.library-compact-bar > svg {
    flex-shrink: 0;
    color: var(--accent);
}

.library-compact-description {
    flex: 1;
    min-width: 0;
}

.library-compact-description h2 {
    font-size: 13px;
    line-height: 1.5;
}

.library-count {
    font-weight: normal;
    color: var(--muted);
}

.library-compact-description p {
    margin: 3px 0 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 12px;
    color: var(--muted);
}

.panel.library-compact-bar > * + * {
    margin-top: 0;
}

.library-compact-bar .button {
    flex-shrink: 0;
}

.library-toggle:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 3px;
}

.panel {
    padding: 20px;
    min-width: 0;
}

.panel > * + *,
article > * + * {
    margin-top: 12px;
}

.shared-library-actions {
    max-width: none;
}

summary {
    cursor: pointer;
    font-weight: 600;
    line-height: 1.6;
}

label {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
    line-height: 1.6;
}

details > label {
    margin-top: 12px;
}

select,
input[type='number'] {
    max-width: 100%;
    padding: 8px 10px;
    color: inherit;
    background: var(--bg);
    border: 1px solid var(--border);
    border-radius: 6px;
    font: inherit;
}

input[type='number'] {
    width: 110px;
}

article {
    padding: 14px 0;
    border-bottom: 1px solid var(--border);
}

article > button + button {
    margin-left: 8px;
}

table {
    width: 100%;
    min-width: 680px;
    table-layout: fixed;
    font-size: 12px;
}

th,
td {
    padding: 10px;
    text-align: left;
    vertical-align: top;
    white-space: normal;
    overflow-wrap: anywhere;
}

th:first-child {
    width: 35%;
}

th:last-child {
    width: 29%;
}

.notice-banner {
    line-height: 1.6;
}

@media (max-width: 640px) {
    .panel {
        padding: 16px;
    }
}

@media (max-width: 640px) {
    .library-compact-bar {
        flex-wrap: wrap;
        gap: 10px;
    }

    .library-compact-description {
        flex-basis: calc(100% - 40px);
    }

    .library-compact-bar .button {
        flex: 1;
    }

    .library-compact-bar > * + * {
        margin-top: 0;
    }
}
</style>
