// Membuat tests/fixtures/js_rtc_expected.json dari fungsi ASLI `sasOf` dan `linkKind` di js/rtc.js lama
// (teks fungsi diekstrak dari sumber asli lalu dijalankan dengan `pc` palsu; bukan ditulis ulang tangan).
// Pemakaian: node scripts/gen_rtc_fixtures.mjs ../SyncLutio-main/js/rtc.js > tests/fixtures/js_rtc_expected.json
import { readFileSync } from 'node:fs';
const src = readFileSync(process.argv[2], 'utf8');
const cut = name => {
  const a = src.indexOf(`async function ${name}(`);
  if (a < 0) throw new Error('tidak ketemu: ' + name);
  const b = src.indexOf('\n}\n', a);
  return src.slice(a, b + 2);
};
const sleep = ms => new Promise(r => setTimeout(r, ms));
// eslint-disable-next-line no-new-func
const make = new Function('sleep', `${cut('sasOf')}\n${cut('linkKind')}\nreturn { sasOf, linkKind };`);
const { sasOf, linkKind } = make(sleep);

const fpA = 'AA:BB:CC:DD:EE:FF:00:11:22:33:44:55:66:77:88:99:AA:BB:CC:DD:EE:FF:00:11:22:33:44:55:66:77:88:99';
const fpB = '01:23:45:67:89:AB:CD:EF:01:23:45:67:89:AB:CD:EF:01:23:45:67:89:AB:CD:EF:01:23:45:67:89:AB:CD:EF';
const sdp = (...lines) => 'v=0\r\n' + lines.join('\r\n') + '\r\n';
const pairs = [
  [sdp(`a=fingerprint:sha-256 ${fpA}`), sdp(`a=fingerprint:sha-256 ${fpB}`)],
  [sdp(`a=fingerprint:sha-256 ${fpB}`), sdp(`a=fingerprint:sha-256 ${fpA}`)],           // urutan terbalik: hasil harus sama
  [sdp(`a=fingerprint:sha-256 ${fpA.toLowerCase()}`), sdp(`a=fingerprint:sha-256 ${fpB.toLowerCase()}`)],
  [sdp('a=group:BUNDLE 0', `a=fingerprint:sha-256 ${fpA}`, 'a=setup:actpass', `a=fingerprint:sha-1 ${fpB}`), sdp(`a=fingerprint:sha-256 ${fpB}`)],
  [sdp(`a=fingerprint:sha-256 ${fpA}`), sdp(`a=fingerprint:sha-256 ${fpA}`)],             // sama
  [sdp('a=fingerprint:sha-256 ab:cd:ef'), sdp('a=fingerprint:sha-256 12:34:56')],
  ['a=fingerprint:x\r\na=fingerprint:sha-1 0a:0b', 'a=fingerprint:sha-256 ff:ee'],       // kemunculan pertama tak sah
  [sdp(`a=fingerprint:sha-256 ${fpA}`), sdp('a=ice-ufrag:abc')],                          // remote tanpa fingerprint -> null
  [sdp('a=ice-ufrag:abc'), sdp(`a=fingerprint:sha-256 ${fpB}`)],
  [sdp(`a=fingerprint:sha-256\t${fpA}`), sdp(`a=fingerprint:sha-256   ${fpB}`)],          // tab / spasi ganda
];
const sas = [];
for (const [l, r] of pairs) {
  const pc = { localDescription: { sdp: l }, remoteDescription: { sdp: r } };
  sas.push([l, r, await sasOf(pc)]);
}

const rec = (id, type, o = {}) => ({ id, type, ...o });
const scen = {
  'host-host (transport)': [rec('T', 'transport', { selectedCandidatePairId: 'P' }), rec('P', 'candidate-pair', { localCandidateId: 'L', remoteCandidateId: 'R', state: 'succeeded' }), rec('L', 'local-candidate', { candidateType: 'host' }), rec('R', 'remote-candidate', { candidateType: 'host' })],
  'host-prflx': [rec('T', 'transport', { selectedCandidatePairId: 'P' }), rec('P', 'candidate-pair', { localCandidateId: 'L', remoteCandidateId: 'R' }), rec('L', 'local-candidate', { candidateType: 'host' }), rec('R', 'remote-candidate', { candidateType: 'prflx' })],
  'srflx-host': [rec('T', 'transport', { selectedCandidatePairId: 'P' }), rec('P', 'candidate-pair', { localCandidateId: 'L', remoteCandidateId: 'R' }), rec('L', 'local-candidate', { candidateType: 'srflx' }), rec('R', 'remote-candidate', { candidateType: 'host' })],
  'relay-lokal': [rec('T', 'transport', { selectedCandidatePairId: 'P' }), rec('P', 'candidate-pair', { localCandidateId: 'L', remoteCandidateId: 'R' }), rec('L', 'local-candidate', { candidateType: 'relay' }), rec('R', 'remote-candidate', { candidateType: 'host' })],
  'relay-remote': [rec('T', 'transport', { selectedCandidatePairId: 'P' }), rec('P', 'candidate-pair', { localCandidateId: 'L', remoteCandidateId: 'R' }), rec('L', 'local-candidate', { candidateType: 'srflx' }), rec('R', 'remote-candidate', { candidateType: 'relay' })],
  'tanpa transport, pair nominated': [rec('P', 'candidate-pair', { state: 'succeeded', nominated: true, localCandidateId: 'L', remoteCandidateId: 'R' }), rec('L', 'local-candidate', { candidateType: 'host' }), rec('R', 'remote-candidate', { candidateType: 'host' })],
  'tanpa transport, pair selected': [rec('P', 'candidate-pair', { state: 'succeeded', selected: true, localCandidateId: 'L', remoteCandidateId: 'R' }), rec('L', 'local-candidate', { candidateType: 'srflx' }), rec('R', 'remote-candidate', { candidateType: 'srflx' })],
  'pair belum succeeded': [rec('P', 'candidate-pair', { state: 'in-progress', nominated: true, localCandidateId: 'L', remoteCandidateId: 'R' })],
  'kosong': [],
  'transport menunjuk id hilang, fallback ke pair': [rec('T', 'transport', { selectedCandidatePairId: 'HILANG' }), rec('P', 'candidate-pair', { state: 'succeeded', nominated: true, localCandidateId: 'L', remoteCandidateId: 'R' }), rec('L', 'local-candidate', { candidateType: 'host' }), rec('R', 'remote-candidate', { candidateType: 'host' })],
  'kandidat hilang -> direct': [rec('T', 'transport', { selectedCandidatePairId: 'P' }), rec('P', 'candidate-pair', { localCandidateId: 'L', remoteCandidateId: 'R' })],
  'dua transport, yang terakhir menang': [rec('T1', 'transport', { selectedCandidatePairId: 'P1' }), rec('T2', 'transport', { selectedCandidatePairId: 'P2' }), rec('P1', 'candidate-pair', { localCandidateId: 'L1', remoteCandidateId: 'R1' }), rec('P2', 'candidate-pair', { localCandidateId: 'L2', remoteCandidateId: 'R2' }), rec('L1', 'local-candidate', { candidateType: 'relay' }), rec('R1', 'remote-candidate', { candidateType: 'relay' }), rec('L2', 'local-candidate', { candidateType: 'host' }), rec('R2', 'remote-candidate', { candidateType: 'host' })],
  'transport tanpa selectedCandidatePairId': [rec('T', 'transport'), rec('P', 'candidate-pair', { state: 'succeeded', nominated: true, localCandidateId: 'L', remoteCandidateId: 'R' }), rec('L', 'local-candidate', { candidateType: 'prflx' }), rec('R', 'remote-candidate', { candidateType: 'host' })],
};
const kinds = [];
for (const [name, recs] of Object.entries(scen)) {
  const stats = new Map(recs.map(r => [r.id, r]));
  const pc = { getStats: async () => stats };
  kinds.push([name, recs, await linkKind(pc)]);
}
console.log(JSON.stringify({ sas, kinds }, null, 1));
