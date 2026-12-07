// Generate isolated PNG correctness fixtures. Never overwrites existing files.
import { mkdir, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { deflateSync } from 'node:zlib';
const directory = process.argv[2];
if (!directory) throw new Error('Pass an empty fixture directory');
await mkdir(path.join(directory, 'images'), { recursive: true });
const crcTable = Array.from({length:256}, (_,i) => { let c=i; for(let k=0;k<8;k++) c=(c&1)?0xedb88320^(c>>>1):c>>>1; return c>>>0; });
function chunk(name, data) {
    const bytes = Buffer.concat([Buffer.from(name),data]); let crc=0xffffffff;
    for(const b of bytes) crc=crcTable[(crc^b)&255]^(crc>>>8);
    const length=Buffer.alloc(4);length.writeUInt32BE(data.length);
    const checksum=Buffer.alloc(4);checksum.writeUInt32BE((crc^0xffffffff)>>>0);
    return Buffer.concat([length,bytes,checksum]);
}
function png(w,h,pixel) {
    const header=Buffer.alloc(13);header.writeUInt32BE(w,0);header.writeUInt32BE(h,4);header[8]=8;header[9]=2;
    const pixels=Buffer.alloc((w*3+1)*h);
    for(let y=0;y<h;y++) for(let x=0;x<w;x++) { const rgb=pixel(x,y); for(let c=0;c<3;c++) pixels[y*(w*3+1)+1+x*3+c]=rgb[c]; }
    return Buffer.concat([Buffer.from([137,80,78,71,13,10,26,10]),chunk('IHDR',header),chunk('IDAT',deflateSync(pixels)),chunk('IEND',Buffer.alloc(0))]);
}
const pixel=(x,y)=>x>=60&&x<140?[230,Math.floor(y/2),50]:[30,Math.floor(x/2),Math.floor(y/2)];
const query=png(200,320,pixel), crop=png(200,208,pixel);
const other=png(200,320,(x,y)=>(Math.floor(x/16)+Math.floor(y/16))%2?[0,0,0]:[255,255,255]);
for(const [name,bytes] of [['query.png',query],['query2.png',crop],['images/copy.png',query],['images/upper.png',crop],['images/other.png',other],
    ['references.tsv','example\tquery.png\nexample\tquery2.png\n'],['labels.tsv','example\timages/copy.png\t1\nexample\timages/upper.png\t1\nexample\timages/other.png\t0\n']]) {
    await writeFile(path.join(directory,name),bytes,{flag:'wx'});
}
console.log(path.resolve(directory));
