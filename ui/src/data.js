let TODAY = '2026-12-11';
let WEEK_START = '2026-12-07';
let FOLDER_RAPAT = 'D:\\Rapat\\wemeet';
const NOW_LABEL = '16.20';
const DAYS = ['Min', 'Sen', 'Sel', 'Rab', 'Kam', 'Jum', 'Sab'];
const DAYS_LONG = ['Minggu', 'Senin', 'Selasa', 'Rabu', 'Kamis', 'Jumat', 'Sabtu'];
const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'Mei', 'Jun', 'Jul', 'Agu', 'Sep', 'Okt', 'Nov', 'Des'];
const MONTHS_LONG = ['Januari', 'Februari', 'Maret', 'April', 'Mei', 'Juni', 'Juli', 'Agustus', 'September', 'Oktober', 'November', 'Desember'];

const PROVIDERS = {
  ollama: { label: 'Ollama (lokal)', short: 'Ollama', place: 'local', models: ['qwen2.5:7b', 'llama3.1:8b', 'gemma2:9b'], needsKey: false, ram: { 'qwen2.5:7b': 5.2, 'llama3.1:8b': 5.6, 'gemma2:9b': 6.8 }, backend: 'ollama', base: 'http://localhost:11434/v1', keyUrl: 'ollama.com/download', blurb: 'Di komputer ini, tanpa key' },
  groq: { label: 'Groq', short: 'Groq', place: 'Groq', models: ['llama-3.3-70b-versatile', 'openai/gpt-oss-120b'], needsKey: true, keyHint: 'gsk_', url: 'api.groq.com', backend: 'groq', keyUrl: 'console.groq.com/keys', blurb: 'Gratis, sangat cepat' },
  gemini: { label: 'Gemini', short: 'Gemini', place: 'Google', models: [], needsKey: true, keyHint: '', url: 'generativelanguage.googleapis.com', backend: 'open_ai_compat', base: 'https://generativelanguage.googleapis.com/v1beta/openai', keyUrl: 'aistudio.google.com/apikey', blurb: 'Gratis dengan akun Google' },
  openrouter: { label: 'OpenRouter', short: 'OpenRouter', place: 'OpenRouter', models: [], needsKey: true, keyHint: 'sk-or-', url: 'openrouter.ai', backend: 'open_ai_compat', base: 'https://openrouter.ai/api/v1', keyUrl: 'openrouter.ai/keys', blurb: 'Model :free, banyak pilihan' },
  cerebras: { label: 'Cerebras', short: 'Cerebras', place: 'Cerebras', models: [], needsKey: true, keyHint: 'csk-', url: 'api.cerebras.ai', backend: 'open_ai_compat', base: 'https://api.cerebras.ai/v1', keyUrl: 'cloud.cerebras.ai', blurb: 'Gratis, sangat cepat' },
  claude: { label: 'Claude', short: 'Claude', place: 'Anthropic', models: ['claude-haiku-5-5', 'claude-sonnet-5-5'], needsKey: true, keyHint: 'sk-ant-', url: 'api.anthropic.com', backend: 'claude', keyUrl: 'console.anthropic.com/settings/keys', blurb: 'Berbayar, kualitas tinggi' },
  compat: { label: 'Kompatibel OpenAI', short: 'API lain', place: 'Penyedia API', models: [], needsKey: true, keyHint: '', url: '', backend: 'open_ai_compat', base: 'https://api.openai.com/v1', blurb: 'OpenAI, LM Studio, lainnya' },
};
const PROV_ORDER = ['groq', 'gemini', 'openrouter', 'cerebras', 'claude', 'compat', 'ollama'];
const WHISPER = [
  { id: 'small-q5', label: 'Small (ringkas)', mb: 190, note: 'Paling ringan dan cepat; cocok untuk laptop lama' },
  { id: 'small', label: 'Small', mb: 488, note: 'Cepat, cukup untuk percakapan yang jelas' },
  { id: 'medium-q5', label: 'Medium (ringkas)', mb: 539, note: 'Seimbang untuk bahasa Indonesia, hemat RAM', rec: 'Disarankan tanpa GPU' },
  { id: 'medium', label: 'Medium', mb: 1533, note: 'Seimbang untuk bahasa Indonesia' },
  { id: 'turbo-q5', label: 'Large v3 Turbo (ringkas)', mb: 574, note: 'Paling akurat, ukuran kecil; dengan GPU sama cepatnya dengan Medium', rec: 'Disarankan dengan GPU' },
  { id: 'turbo', label: 'Large v3 Turbo', mb: 1624, note: 'Paling akurat, paling berat' },
];
const whisperOf = (id) => WHISPER.find((w) => w.id === id) || WHISPER[2];
const LANGS = [['id', 'Indonesia'], ['en', 'Inggris'], ['jv', 'Jawa'], ['su', 'Sunda'], ['ms', 'Melayu'], ['ar', 'Arab'], ['zh', 'Mandarin'], ['ja', 'Jepang']];

const actions = [
  { id: 'a1', mid: 'm1', text: 'Kirim catatan rilis 0.4 ke tim QA', owner: 'Saya', due: '2026-12-14', done: false },
  { id: 'a2', mid: 'm1', text: 'Perbaiki rekaman yang berhenti saat perangkat keluaran berganti (Windows 11)', owner: 'Bagas', due: '2026-12-16', done: false },
  { id: 'a3', mid: 'm1', text: 'Tambahkan opsi berhenti otomatis setelah 3 menit audio hening', owner: 'Saya', due: '2026-12-18', done: false },
  { id: 'a4', mid: 'm2', text: 'Revisi layar Ringkasan AI: tombol tes koneksi tepat di bawah kolom key', owner: 'Sari', due: '2026-12-14', done: false },
  { id: 'a5', mid: 'm2', text: 'Kirim ekspor Figma layar Audio ke Bagas', owner: 'Saya', due: '2026-12-11', done: false },
  { id: 'a6', mid: 'm3', text: 'Tulis spesifikasi pemilih penyedia ringkasan', owner: 'Saya', due: '2026-12-16', done: false },
  { id: 'a7', mid: 'm3', text: 'Uji whisper-rs dengan Vulkan di dua laptop dan catat kecepatannya', owner: 'Bagas', due: '2026-12-17', done: false },
  { id: 'a8', mid: 'm3', text: 'Siapkan data uji rekaman 30 menit berbahasa Indonesia', owner: 'Rina', due: '2026-12-14', done: false },
  { id: 'a9', mid: 'm3', text: 'Hitung perkiraan biaya Groq untuk 20 rapat per bulan', owner: 'Saya', due: '2026-12-11', done: true },
  { id: 'a10', mid: 'm4', text: 'Atur sesi pairing untuk modul audio loopback', owner: 'Saya', due: '2026-12-14', done: false },
  { id: 'a11', mid: 'm6', text: 'Kirim umpan balik kandidat QA ke HR', owner: 'Saya', due: '2026-12-09', done: false },
  { id: 'a12', mid: 'm7', text: 'Perbarui dokumentasi fitur ekspor', owner: 'Saya', due: '2026-12-10', done: true },
  { id: 'a13', mid: 'm9', text: 'Susun peta jalan kuartal pertama', owner: 'Saya', due: '2026-12-04', done: true },
  { id: 'a14', mid: 'm9', text: 'Kumpulkan masukan dari pengguna awal', owner: 'Rina', due: '2026-12-08', done: true },
];

// Rapat; turns: [detik, 'me' | 'them', teks]
const meetings = [
  {
    id: 'm1', title: 'Evaluasi rilis versi 0.4', date: '2026-12-11', start: '10:00', dur: 2472, src: 'Google Meet',
    stt: 'Whisper medium', sum: { engine: 'groq', model: 'llama-3.3-70b-versatile' }, chars: 31420, status: 'ok',
    summary: {
      text: 'Build 0.4 lolos 41 dari 44 skenario uji. Tiga kegagalan, semuanya di Windows 11, terjadi saat perangkat keluaran audio berganti di tengah rapat. Perbaikan yang membuat ulang stream perekaman diperkirakan dua hari kerja. Rilis 0.4 digeser ke Kamis, 17 Desember, dengan satu hari cadangan.',
      decisions: ['Rilis 0.4 digeser ke Kamis, 17 Desember 2026 (cadangan: Jumat, 18 Desember)', 'Unduhan model diperiksa dengan checksum sebelum dipakai', 'Jika ringkasan gagal, tampilkan pesan dan tombol coba lagi; transkrip tetap tersimpan'],
      questions: ['Apakah Windows 10 perlu diuji ulang setelah perbaikan loopback?'],
    },
    turns: [
      [8, 'me', 'Oke, kita mulai. Agenda hari ini cuma dua: status build 0.4 dan keputusan tanggal rilis.'],
      [21, 'them', 'Dari sisi QA, build kemarin sore lolos 41 dari 44 skenario. Tiga yang gagal semuanya di perekaman audio sistem.'],
      [135, 'me', 'Gagalnya di Windows 11 atau 10? Karena loopback di dua versi itu perilakunya beda.'],
      [151, 'them', 'Windows 11 semua, di Windows 10 aman. Bagas sudah mereproduksinya: penyebabnya perangkat keluaran berganti saat rapat, misalnya headset dicabut.'],
      [348, 'me', 'Itu sering terjadi di dunia nyata. Kalau tidak kita tangani, rekaman berhenti diam-diam dan pengguna baru sadar setelah rapat selesai.'],
      [365, 'them', 'Setuju. Perbaikannya membuat ulang stream setiap kali perangkat default berubah. Kira-kira dua hari kerja, ditambah tes manual.'],
      [690, 'me', 'Bagaimana dengan unduhan model? Ada keluhan model medium gagal di tengah jalan.'],
      [702, 'them', 'Unduhan sekarang bisa dilanjutkan, tapi di koneksi putus-putus berkasnya kadang rusak. Kami tambahkan pemeriksaan checksum sebelum model dipakai.'],
      [1040, 'me', 'Soal ringkasan: Groq kena batas permintaan kemarin waktu saya uji beberapa rapat berturut-turut.'],
      [1056, 'them', 'Kita tampilkan pesan yang jelas dan tombol coba lagi. Transkrip jangan sampai hilang; ringkasan bisa diulang kapan saja.'],
      [1502, 'me', 'Oke. Jadi tanggal rilis. Kalau perbaikan loopback selesai Rabu dan QA dua hari, rilis Kamis 17 Desember realistis?'],
      [1519, 'them', 'Realistis, asal tidak ada temuan baru. Kita beri satu hari cadangan; kalau ada temuan, mundur ke Jumat.'],
      [2020, 'me', 'Putusannya: rilis 0.4 digeser ke Kamis 17 Desember. Saya kirim catatan rilis ke QA hari Senin.'],
      [2038, 'them', 'Bagas mulai dari perbaikan loopback hari ini. Sari minta tombol tes koneksi dipindah, dan itu bisa ikut masuk 0.4.'],
      [2290, 'me', 'Satu lagi dari saya: opsi berhenti otomatis kalau audio sistem hening tiga menit, supaya lupa menekan stop tidak menghasilkan rekaman tiga jam.'],
      [2430, 'me', 'Cukup. Terima kasih semuanya.'],
    ],
    notes: 'Cek ulang Windows 10 setelah perbaikan loopback.\nKirim catatan rilis Senin pagi.',
    cites: { rilis: [1502, 1519, 2020], penyebab: [151, 348], model: [702], ringkasan: [1040, 1056] },
  },
  {
    id: 'm2', title: 'Review desain layar pengaturan', date: '2026-12-10', start: '15:30', dur: 1668, src: 'Zoom',
    stt: 'Whisper medium', sum: { engine: 'groq', model: 'llama-3.3-70b-versatile' }, chars: 18205, status: 'ok',
    summary: {
      text: 'Tim meninjau desain layar Pengaturan. Kolom API key diletakkan tepat di bawah pilihan penyedia, dan key yang sudah tersimpan hanya menampilkan empat karakter terakhir. Alur data (audio, transkrip, ringkasan) akan digambar dengan garis batas komputer. Ekspor Figma layar Audio dikirim hari ini.',
      decisions: ['Key tersimpan hanya menampilkan empat karakter terakhir, dengan tombol hapus', 'Tombol tes koneksi diletakkan tepat di bawah kolom key', 'Alur data digambar dengan garis batas komputer'],
      questions: [],
    },
    turns: [
      [10, 'me', 'Saya mulai dari layar Ringkasan AI. Pengguna memilih satu dari empat penyedia: Ollama lokal, Claude, Groq, atau yang kompatibel dengan OpenAI.'],
      [34, 'them', 'Dari sisi desain, kolom API key sebaiknya langsung di bawah pilihan penyedia, bukan di halaman terpisah.'],
      [252, 'me', 'Key tidak boleh tampil lagi setelah disimpan. Hanya empat karakter terakhir dan tombol hapus.'],
      [270, 'them', 'Setuju. Tombol tes koneksi kita taruh persis di bawah kolom key, supaya hasilnya terlihat di tempat.'],
      [545, 'me', 'Kita butuh sesuatu yang menunjukkan data apa yang keluar dari komputer. Pengguna mau tahu dengan jelas, bukan membaca kebijakan privasi.'],
      [562, 'them', 'Gambar alur sederhana: audio, transkrip, ringkasan. Bagian yang meninggalkan komputer diberi garis batas.'],
      [1060, 'me', 'Untuk layar Audio, meter level harus bergerak supaya pengguna yakin mikrofon dan audio sistem terbaca.'],
      [1082, 'me', 'Saya kirim ekspor Figma layar Audio hari ini. Sari, revisi layar Ringkasan AI mulai Senin ya.'],
      [1095, 'them', 'Siap.'],
    ],
    notes: '', cites: {},
  },
  {
    id: 'm3', title: 'Perencanaan sprint 12', date: '2026-12-09', start: '09:30', dur: 3485, src: 'Microsoft Teams',
    stt: 'Whisper medium', sum: { engine: 'ollama', model: 'qwen2.5:7b' }, chars: 0, status: 'ok',
    summary: {
      text: 'Sprint 12 berfokus pada pemilih penyedia ringkasan dan opsi Ollama lokal, dengan kapasitas 11 hari kerja. Data uji rekaman 30 menit berbahasa Indonesia disiapkan sebelum Senin, 14 Desember. Percepatan Vulkan akan diuji di dua laptop, dan perkiraan biaya Groq untuk 20 rapat per bulan sudah dihitung.',
      decisions: ['Fokus sprint 12: pemilih penyedia ringkasan dan opsi Ollama', 'Kapasitas tim 11 hari kerja', 'Data uji: rekaman 30 menit berbahasa Indonesia'],
      questions: ['Apakah Vulkan memberi percepatan berarti di laptop tanpa GPU khusus?'],
    },
    turns: [
      [12, 'me', 'Sprint 12 fokusnya ringkasan lewat API key dan pilihan Ollama. Kapasitas tim kita sebelas hari kerja.'],
      [40, 'them', 'Dari sisi uji, kita butuh data rekaman tiga puluh menit berbahasa Indonesia supaya hasil transkripsi bisa dibandingkan.'],
      [740, 'me', 'Untuk pemilih penyedia ringkasan, saya tulis spesifikasinya dulu supaya desain dan kode searah.'],
      [764, 'them', 'Apakah whisper-rs dengan Vulkan pernah dicoba di laptop tanpa GPU khusus?'],
      [778, 'them', 'Belum. Saya uji di dua laptop minggu ini dan catat kecepatannya dibanding CPU saja.'],
      [1815, 'me', 'Soal biaya Groq untuk dua puluh rapat sebulan, sudah saya hitung dan hasilnya kecil sekali.'],
      [2525, 'them', 'Data uji rekaman saya siapkan sebelum Senin.'],
    ],
    notes: '', cites: {},
  },
  {
    id: 'm4', title: '1:1 dengan Rina', date: '2026-12-09', start: '14:00', dur: 1470, src: 'Google Meet',
    stt: 'Whisper medium', sum: { engine: 'ollama', model: 'qwen2.5:7b' }, chars: 0, status: 'ok',
    summary: {
      text: 'Rina mengerjakan modul audio dan menemukan banyak kasus tepi pada loopback Windows, terutama saat perangkat berganti. Disepakati sesi pairing hari Senin siang dengan log tiga kasus gagal; prioritas pertama adalah perbaikan rekaman yang berhenti saat headset dicabut.',
      decisions: ['Sesi pairing modul audio loopback pada Senin siang', 'Prioritas: rekaman berhenti saat headset dicabut'],
      questions: [],
    },
    turns: [
      [15, 'me', 'Bagaimana rasanya mengerjakan modul audio sejauh ini?'],
      [30, 'them', 'Seru, tapi loopback di Windows banyak kasus tepi. Saya butuh waktu lebih untuk perangkat yang berganti.'],
      [490, 'me', 'Mari kita atur sesi pairing supaya tidak kamu tanggung sendiri.'],
      [505, 'them', 'Boleh, Senin siang. Saya bawa log dari tiga kasus yang gagal.'],
      [1080, 'me', 'Satu lagi, apa yang bisa saya bantu supaya bebanmu lebih ringan?'],
      [1100, 'them', 'Prioritaskan dulu perbaikan rekaman berhenti saat headset dicabut, yang lain bisa menyusul.'],
    ],
    notes: '', cites: {},
  },
  {
    id: 'm5', title: 'Retrospektif sprint 11', date: '2026-12-08', start: '16:00', dur: 2720, src: 'Zoom',
    stt: 'Whisper medium', sum: { engine: 'groq', model: 'llama-3.3-70b-versatile' }, chars: 22860, status: 'failed',
    error: { code: 429, at: '16:47', wait: 12 },
    summary: null,
    pending: {
      summary: {
        text: 'Retrospektif sprint 11: pengalaman mengunduh model dinilai jauh membaik. Transkrip langsung kadang tertinggal beberapa detik di laptop tanpa GPU. Disepakati menampilkan indikator ketertinggalan dalam detik dan memasukkannya ke backlog sprint 12.',
        decisions: ['Tampilkan indikator ketertinggalan transkrip dalam detik', 'Masukkan ke backlog sprint 12'],
        questions: [],
      },
      actions: [{ id: 'a15', mid: 'm5', text: 'Masukkan indikator ketertinggalan transkrip ke backlog sprint 12', owner: 'Saya', due: '2026-12-14', done: false }],
    },
    turns: [
      [10, 'me', 'Kita mulai dari yang berjalan baik di sprint 11.'],
      [25, 'them', 'Pengalaman mengunduh model jauh lebih baik, ada progres dan bisa dilanjutkan.'],
      [880, 'them', 'Yang kurang: transkrip langsung kadang tertinggal beberapa detik di laptop tanpa GPU.'],
      [898, 'me', 'Kita catat sebagai masalah, tapi bukan penghalang rilis.'],
      [1830, 'them', 'Usul: tampilkan indikator tertinggal berapa detik, supaya pengguna tidak bingung.'],
      [1848, 'me', 'Setuju, kita masukkan ke backlog sprint 12.'],
    ],
    notes: '', cites: {},
  },
  {
    id: 'm6', title: 'Wawancara kandidat QA', date: '2026-12-07', start: '11:00', dur: 2200, src: 'Tatap muka', mode: 'offline',
    stt: 'Whisper medium', sum: { engine: 'ollama', model: 'qwen2.5:7b' }, chars: 0, status: 'ok',
    summary: {
      text: 'Wawancara kandidat QA yang berpengalaman tiga tahun menguji aplikasi Windows. Pendekatan pengujian perangkat keras memakai matriks perangkat dan skenario cabut-pasang. Dijanjikan kabar paling lambat Rabu, 9 Desember.',
      decisions: [], questions: [],
    },
    turns: [
      [20, 'me', 'Ceritakan pengalamanmu menguji aplikasi desktop.'],
      [40, 'them', 'Tiga tahun terakhir saya menguji aplikasi Windows, termasuk instalasi dan pembaruan otomatis.'],
      [1210, 'me', 'Bagaimana pendekatanmu menguji fitur yang bergantung pada perangkat keras seperti audio?'],
      [1230, 'them', 'Saya buat matriks perangkat dan skenario cabut-pasang, lalu mencatat hasilnya per versi Windows.'],
      [2090, 'me', 'Terima kasih. Kami kabari paling lambat Rabu.'],
    ],
    notes: '', cites: {},
  },
  {
    id: 'm7', title: 'Demo internal fitur ekspor', date: '2026-12-04', start: '13:00', dur: 1935, src: 'Google Meet',
    stt: 'Whisper medium', sum: { engine: 'groq', model: 'llama-3.3-70b-versatile' }, chars: 12910, status: 'ok',
    summary: {
      text: 'Demo ekspor ke Markdown: ringkasan, tindak lanjut, lalu transkrip lengkap dengan stempel waktu. Pengguna bisa memilih bagian mana yang diekspor. Dokumentasi perlu diperbarui.',
      decisions: ['Ekspor memakai kotak centang per bagian'], questions: [],
    },
    turns: [
      [15, 'me', 'Saya demokan ekspor ke Markdown: ringkasan, tindak lanjut, lalu transkrip lengkap dengan stempel waktu.'],
      [50, 'them', 'Bisa memilih bagian mana saja yang diekspor?'],
      [65, 'me', 'Bisa, ada kotak centang per bagian.'],
      [1210, 'them', 'Dokumentasinya perlu diperbarui supaya pengguna tahu.'],
    ],
    notes: '', cites: {},
  },
  {
    id: 'm8', title: 'Sinkron mingguan tim', date: '2026-12-03', start: '10:00', dur: 1780, src: 'Zoom',
    stt: 'Whisper medium', sum: { engine: 'groq', model: 'llama-3.3-70b-versatile' }, chars: 9870, status: 'ok',
    summary: { text: 'Pembaruan status mingguan. Tidak ada hambatan baru dan tidak ada tindak lanjut.', decisions: [], questions: [] },
    turns: [
      [12, 'me', 'Ada hambatan minggu ini?'],
      [20, 'them', 'Tidak ada, semuanya sesuai rencana.'],
      [1700, 'me', 'Kalau begitu kita lanjut. Terima kasih.'],
    ],
    notes: '', cites: {},
  },
  {
    id: 'm9', title: 'Prioritas kuartal pertama', date: '2026-12-01', start: '15:00', dur: 3065, src: 'Microsoft Teams',
    stt: 'Whisper medium', sum: { engine: 'ollama', model: 'qwen2.5:7b' }, chars: 0, status: 'ok',
    summary: {
      text: 'Prioritas kuartal pertama: perekaman yang andal di Windows, ringkasan dengan API key atau Ollama, dan pengujian dengan pengguna awal. Peta jalan disusun oleh Saya; masukan pengguna awal dikumpulkan oleh Rina.',
      decisions: ['Tiga prioritas Q1: perekaman andal, ringkasan fleksibel, uji pengguna awal'], questions: [],
    },
    turns: [
      [20, 'me', 'Ada tiga hal yang menurut saya harus beres di kuartal pertama.'],
      [45, 'them', 'Perekaman yang andal di Windows, ringkasan yang fleksibel, dan uji dengan pengguna awal.'],
      [2400, 'me', 'Saya susun peta jalannya minggu ini.'],
      [2418, 'them', 'Saya kumpulkan masukan dari pengguna awal.'],
    ],
    notes: '', cites: {},
  },
];

// Log pengiriman ke luar komputer
const sendLog = [
  { at: '2026-12-11 10:43', mid: 'm1', to: 'Groq', what: 'Teks transkrip untuk ringkasan', chars: 31420, result: 'ok' },
  { at: '2026-12-10 15:59', mid: 'm2', to: 'Groq', what: 'Teks transkrip untuk ringkasan', chars: 18205, result: 'ok' },
  { at: '2026-12-08 16:47', mid: 'm5', to: 'Groq', what: 'Teks transkrip untuk ringkasan', chars: 22860, result: 'ditolak (429)' },
  { at: '2026-12-04 13:34', mid: 'm7', to: 'Groq', what: 'Teks transkrip untuk ringkasan', chars: 12910, result: 'ok' },
  { at: '2026-12-03 10:31', mid: 'm8', to: 'Groq', what: 'Teks transkrip untuk ringkasan', chars: 9870, result: 'ok' },
];
const storage = { audioMB: 388, textMB: 2.4, models: { medium: 1533 } };

// Demo rekaman yang sedang berjalan
const liveScript = [
  ['me', 'Baik, kita mulai. Topik hari ini jadwal uji coba untuk pengguna awal di bulan Januari.'],
  ['them', 'Kami usulkan dua gelombang: sepuluh orang di minggu kedua Januari, lalu dua puluh orang di minggu keempat.'],
  ['me', 'Sepuluh orang pertama sebaiknya memakai Windows 11 dengan RAM 16 gigabita, supaya sesuai dengan target kita.'],
  ['them', 'Betul. Tapi kita juga butuh minimal tiga orang dengan RAM delapan gigabita untuk melihat batas modelnya.'],
  ['me', 'Setuju. Untuk yang RAM delapan, kita sarankan model Whisper small dan ringkasan lewat API.'],
  ['them', 'Perlu panduan singkat memasang Ollama, karena sebagian peserta belum pernah memakainya.'],
  ['me', 'Saya tulis panduannya, satu halaman, lengkap dengan perintah unduh model yang disarankan.'],
  ['them', 'Soal umpan balik, kita kumpulkan lewat formulir sederhana setiap Jumat, tiga pertanyaan saja.'],
  ['me', 'Pertanyaannya: apa yang paling membantu, apa yang paling mengganggu, dan apakah ringkasannya akurat.'],
  ['them', 'Ditambah satu soal privasi: apakah mereka nyaman dengan data yang tersimpan di komputer sendiri.'],
  ['me', 'Bagus. Peserta gelombang pertama harus sudah terdaftar paling lambat Jumat, 8 Januari.'],
  ['them', 'Oke, saya siapkan daftar calon dan kirim undangan hari Senin.'],
  ['me', 'Ada risiko lain? Saya khawatir rekaman audio sistem gagal kalau headset dicabut.'],
  ['them', 'Itu sedang diperbaiki di versi nol koma empat, jadi seharusnya beres sebelum uji coba.'],
  ['me', 'Kalau begitu cukup untuk hari ini. Terima kasih.'],
  ['them', 'Sama-sama, sampai jumpa.'],
];
const liveSummaryParts = {
  text: [
    [2, 'Uji coba pengguna awal direncanakan dalam dua gelombang: 10 orang di minggu kedua Januari dan 20 orang di minggu keempat.'],
    [5, 'Peserta dengan RAM 8 GB akan memakai Whisper small dan ringkasan lewat API.'],
    [8, 'Umpan balik dikumpulkan lewat formulir tiga pertanyaan setiap Jumat.'],
    [11, 'Peserta gelombang pertama harus terdaftar paling lambat Jumat, 8 Januari 2027.'],
  ],
  decisions: [
    [2, 'Uji coba dua gelombang: 10 orang lalu 20 orang'],
    [4, 'Minimal tiga peserta dengan RAM 8 GB'],
    [11, 'Pendaftaran gelombang pertama ditutup Jumat, 8 Januari 2027'],
  ],
  actions: [
    [7, { text: 'Tulis panduan satu halaman memasang Ollama dan model yang disarankan', owner: 'Saya', due: '2026-12-18' }],
    [12, { text: 'Siapkan daftar calon dan kirim undangan uji coba', owner: 'Mereka', due: '2026-12-14' }],
  ],
};

function askMeeting(m, q) {
  const s = q.toLowerCase();
  const mine = actions.filter((a) => a.mid === m.id && a.owner === 'Saya');
  const cites = m.cites || {};
  if (/keputusan|putus|sepakat/.test(s)) {
    const d = m.summary ? m.summary.decisions : [];
    return d.length ? { text: 'Keputusannya: ' + d.map((x, i) => `${i + 1}) ${x}`).join('; ') + '.', cites: cites.rilis || [] } : { text: 'Tidak ada keputusan yang tercatat di rapat ini.', cites: [] };
  }
  if (/tugas|tindak|harus saya|kerjakan/.test(s)) {
    return mine.length ? { text: 'Tugasmu: ' + mine.map((a) => `${a.text} (batas ${fmtDateShort(a.due)})`).join('; ') + '.', cites: [] } : { text: 'Tidak ada tindak lanjut atas namamu di rapat ini.', cites: [] };
  }
  if (m.id === 'm1') {
    if (/kapan|tanggal|rilis/.test(s)) return { text: 'Rilis 0.4 digeser ke Kamis, 17 Desember 2026. Ada satu hari cadangan: kalau muncul temuan baru, rilis mundur ke Jumat, 18 Desember.', cites: cites.rilis };
    if (/gagal|penyebab|windows|kenapa/.test(s)) return { text: 'Tiga skenario yang gagal semuanya di Windows 11. Penyebabnya perangkat keluaran audio berganti di tengah rapat (misalnya headset dicabut), sehingga rekaman audio sistem berhenti.', cites: cites.penyebab };
    if (/model|unduh/.test(s)) return { text: 'Unduhan model sudah bisa dilanjutkan. Karena berkas kadang rusak di koneksi putus-putus, ditambahkan pemeriksaan checksum sebelum model dipakai.', cites: cites.model };
    if (/ringkas|groq|batas/.test(s)) return { text: 'Groq sempat membatasi permintaan saat beberapa rapat diuji berturut-turut. Aplikasi akan menampilkan pesan jelas dan tombol coba lagi, tanpa menghilangkan transkrip.', cites: cites.ringkasan };
  }
  return { text: 'Saya tidak menemukan jawaban itu di transkrip rapat ini.', cites: [] };
}
function suggestions(m) {
  if (m.id === 'm1') return ['Kapan rilis 0.4?', 'Apa penyebab tiga tes yang gagal?', 'Apa tugas saya?'];
  return ['Apa saja keputusannya?', 'Apa tugas saya?'];
}

// Jalur suara tiruan yang selalu sama
function rng(seed) { let a = 0; for (const c of seed) a = (a * 31 + c.charCodeAt(0)) | 0; return () => { a |= 0; a = (a + 0x6d2b79f5) | 0; let t = Math.imul(a ^ (a >>> 15), 1 | a); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296; }; }
function buildLanes(m) {
  if (m._lanes) return m._lanes;
  const r = rng(m.id), me = [], them = [];
  let t = 4, who = r() > 0.5 ? 'me' : 'them';
  while (t < m.dur - 6) {
    const block = 25 + r() * 110, end = Math.min(m.dur - 4, t + block);
    let u = t;
    while (u < end) {
      const len = 3 + r() * 11;
      (who === 'me' ? me : them).push([u, Math.min(u + len, end)]);
      u += len + 0.6 + r() * 2.6;
    }
    t = end + 1 + r() * 4;
    who = r() > 0.28 ? (who === 'me' ? 'them' : 'me') : who;
  }
  for (const [s, w] of m.turns) (w === 'me' ? me : them).push([s, Math.min(m.dur - 1, s + 12 + r() * 14)]);
  const share = (a) => a.reduce((x, [s, e]) => x + (e - s), 0);
  const a = share(me), b = share(them);
  m._lanes = { me, them, mePct: Math.round((a / (a + b)) * 100) };
  return m._lanes;
}

// Format angka dan waktu
const pad2 = (n) => String(n).padStart(2, '0');
function fmtDur(sec) { sec = Math.round(sec); const h = Math.floor(sec / 3600), m = Math.floor((sec % 3600) / 60), s = sec % 60; return h ? `${h}:${pad2(m)}:${pad2(s)}` : `${pad2(m)}:${pad2(s)}`; }
function fmtHM(sec) { const m = Math.round(sec / 60), h = Math.floor(m / 60); return h ? `${h} j ${pad2(m % 60)} m` : `${m} m`; }
function parseDate(iso) { const [y, m, d] = iso.split('-').map(Number); return new Date(y, m - 1, d); }
function fmtDateShort(iso) { const d = parseDate(iso); return `${DAYS[d.getDay()]} ${d.getDate()} ${MONTHS[d.getMonth()]}`; }
function fmtDateLong(iso) { const d = parseDate(iso); return `${DAYS_LONG[d.getDay()]}, ${d.getDate()} ${MONTHS_LONG[d.getMonth()]} ${d.getFullYear()}`; }
function endTime(m) { const [h, mi] = m.start.split(':').map(Number); const t = h * 60 + mi + Math.round(m.dur / 60); return `${pad2(Math.floor(t / 60))}.${pad2(t % 60)}`; }
function dayDiff(a, b) { return Math.round((parseDate(a) - parseDate(b)) / 86400000); }
const nfID = new Intl.NumberFormat('id-ID');
const fmtN = (n) => nfID.format(n);
const fmtDec = (n, d = 1) => new Intl.NumberFormat('id-ID', { minimumFractionDigits: d, maximumFractionDigits: d }).format(n);
function fmtMB(mb) { return mb >= 1000 ? `${fmtDec(mb / 1000, 2)} GB` : `${fmtDec(mb, mb < 10 ? 1 : 0)} MB`; }
function esc(v) { return String(v).replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c]); }

// Angka yang tampil di dua tempat harus sama
(() => {
  const week = meetings.filter((m) => m.date >= '2026-12-07');
  console.assert(week.length === 6, 'rapat minggu ini harus 6');
  console.assert(week.reduce((s, m) => s + m.dur, 0) === 14015, 'total detik minggu ini');
  const wk = sendLog.filter((l) => l.at >= '2026-12-07');
  console.assert(wk.reduce((s, l) => s + l.chars, 0) === 72485, 'karakter terkirim minggu ini');
  console.assert(actions.filter((a) => a.owner === 'Saya' && !a.done).length === 6, 'tindak lanjut terbuka milik saya');
  for (const m of meetings) for (const t of m.turns) console.assert(t[0] < m.dur, 'giliran di luar durasi: ' + m.id);
})();
