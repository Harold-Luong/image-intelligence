// Run only against an isolated native app/cache/profile and generated fixtures.
import assert from 'node:assert/strict';
import path from 'node:path';
const { chromium } = await import(process.env.PLAYWRIGHT_MODULE || 'playwright');
assert.ok(process.env.MULTIREFERENCE_FIXTURE, 'Set MULTIREFERENCE_FIXTURE to the generated fixture directory');
const fixture=path.resolve(process.env.MULTIREFERENCE_FIXTURE);
const browser=await chromium.connectOverCDP(process.env.NATIVE_CDP || 'http://127.0.0.1:9237');
try {
    const page=browser.contexts()[0].pages()[0];
    await page.waitForFunction(()=>!!window.__TAURI_INTERNALS__);
    const report=await page.evaluate(async ({directory,query,query2})=>{
        const core=window.__TAURI_INTERNALS__;
        const events=[];const callback=core.transformCallback(value=>events.push(value));const onProgress=`__CHANNEL__:${callback}`;
        const options={threshold:null,limit:500,exclude_query:true,exclude_exact_duplicates:false};
        const ms={full_image:true,upper_region:true,lower_region:true,cross_view:true,strategy:'weighted_average',weights:[.3,.3,.25,.15]};
        const fusion={mode:'hybrid',weights:{max_weight:.5,average_weight:.3,centroid_weight:.2},multiscale:ms};
        const request=(id,paths,configuration=fusion,opts=options)=>({request:{request_id:id,query_images:paths,options:opts,fusion:configuration},onProgress});
        const selected=await core.invoke('authorize_reference_images',{imagePaths:[query,query2,query+'.missing']});
        const info=await core.invoke('index_image_collection',{directory,onProgress});
        const standard=await core.invoke('retrieve_similar_images',{queryImage:query,options});
        const single=await core.invoke('retrieve_reference_images',request('single',[query],{...fusion,multiscale:null}));
        const baseline=await core.invoke('retrieve_multiscale_images',{queryImage:query,options,config:ms,onProgress});
        const singleMs=await core.invoke('retrieve_reference_images',request('single-ms',[query]));
        const cold=await core.invoke('retrieve_reference_images',request('cold',[query,query2,query]));
        const modes=[];
        for(const mode of ['max','average','centroid','hybrid']) modes.push(await core.invoke('retrieve_reference_images',request(mode,[query,query2],{...fusion,mode,weights:{max_weight:7,average_weight:2,centroid_weight:1}})));
        const excluded=await core.invoke('retrieve_reference_images',request('excluded',[query,query2],fusion,{...options,exclude_exact_duplicates:true}));
        const alias=await core.invoke('retrieve_reference_images',request('alias',[query,`${directory}/copy.png`],fusion,{...options,limit:1}));
        let cancelled;
        const searching=core.invoke('retrieve_reference_images',request('cancel-me',[query,query2])).then(()=>({unexpectedSuccess:true}),e=>e);
        // Invoke commands are dispatched in order; cancellation has its own state lock.
        const accepted=await core.invoke('cancel_image_search',{requestId:'cancel-me'});
        cancelled=await searching;
        const recovered=await core.invoke('retrieve_reference_images',request('recovered',[query,query2]));
        const staleCancel=await core.invoke('cancel_image_search',{requestId:'cancel-me'});
        const imageLoads=await Promise.all(selected.paths.map(imagePath=>new Promise(resolve=>{
            const image=new Image();const timer=setTimeout(()=>resolve(false),10000);
            image.onload=()=>{clearTimeout(timer);resolve(true);};image.onerror=()=>{clearTimeout(timer);resolve(false);};image.src=core.convertFileSrc(imagePath,'asset');
        })));
        core.unregisterCallback(callback);
        return {selected,info,standard,single,baseline,singleMs,cold,modes,excluded,alias,accepted,cancelled,recovered,staleCancel,imageLoads,eventCount:events.length};
    },{directory:path.join(fixture,'images'),query:path.join(fixture,'query.png'),query2:path.join(fixture,'query2.png')});
    const ranks=r=>r.results.map(h=>[h.image_path,h.similarity]);
    assert.equal(report.selected.paths.length,2);assert.equal(report.selected.warnings.length,1);
    assert.deepEqual(report.imageLoads,[true,true]);
    assert.deepEqual(ranks(report.standard),ranks(report.single));assert.deepEqual(ranks(report.baseline),ranks(report.singleMs));
    assert.equal(report.cold.multi_reference.references.length,2);assert.equal(report.cold.multi_reference.rejected_references.length,1);
    assert.equal(report.cold.total_candidates,3);
    for(const mode of report.modes){assert.equal(mode.results.length,3);assert.equal(mode.multi_reference.cache.new_global_embeddings+mode.multi_reference.cache.new_multiscale_embeddings,0);}
    assert.equal(report.excluded.total_candidates,1);assert.equal(report.excluded.results[0].file_name,'other.png');
    assert.equal(report.alias.multi_reference.single_reference_compatibility,true);assert.equal(report.alias.total_candidates,2);
    assert.equal(report.alias.total_matches,2);assert.equal(report.alias.results.length,1);assert.notEqual(report.alias.results[0].file_name,'copy.png');
    assert.equal(report.accepted,true);assert.equal(report.cancelled.code,'cancelled');assert.equal(report.staleCancel,false);
    assert.equal(report.recovered.results.length,3);assert.ok(report.eventCount>0);
    console.log(JSON.stringify({status:'PASS: native authorization/asset previews, single parity, actual multi-reference ONNX/cache, four fusion modes, SHA exclusions, cancellation and recovery',
        cold_ms:report.cold.elapsed_ms,warm_ms:report.recovered.elapsed_ms,cache:report.recovered.multi_reference.cache},null,2));
} finally {await browser.close();}
