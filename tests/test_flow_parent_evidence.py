"""Group-local optional Flow evidence, using synthetic inputs only."""
import subprocess
from pathlib import Path


def test_parent_evidence_loader():
    subprocess.run(["node", "--input-type=module"], cwd=Path(__file__).resolve().parents[1],
                   check=True, text=True, input="""
        import assert from 'node:assert/strict';
        import {loadParentEvidence} from './flow/lazy/parent-evidence.js';

        const signal = {id: 2, observed_delta_mz: 0, parent: null,
                        hypothesis: null, why: null, site: null};
        const alternatives = [{state:'unsupported'}, {state:'excluded'}];
        const product = {...signal, hypothesis:{alternatives}};
        const group = rows => ({schema:'tp-evidence/1', parent_row:1, rows});
        const read = doc => loadParentEvidence(1, async name => {
            assert.equal(name, 'tp-evidence.json');
            return JSON.stringify(doc);
        });

        const [first, second] = await Promise.all([
            read(group([product])), read(group([signal]))
        ]);
        assert.deepEqual(first.get(2), product);
        assert.deepEqual(second.get(2), signal);
        assert.equal(first.get(3), undefined);
        assert.equal((await read(group([]))).size, 0);

        for (const text of [null, undefined, '', '{', 'null']) {
            assert.equal(await loadParentEvidence(1, async () => text), null);
        }
        assert.equal(await loadParentEvidence(1, async () => {throw Error('Missing')}), null);
        for (const doc of [
            {...group([signal]), schema:'tp-evidence/2'},
            {...group([signal]), parent_row:3},
            group({}), group([null]), group([signal, product]),
            group([{...signal, id:1}]), group([{...signal, id:'2'}]),
            group([{...signal, observed_delta_mz:null}])
        ]) assert.equal(await read(doc), null);
    """)
