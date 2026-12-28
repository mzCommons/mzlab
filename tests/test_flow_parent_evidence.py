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
        const read = doc => loadParentEvidence("A", "one", 1, async (g, s) => {
            assert.equal(g, "A");
            assert.equal(s, "one");
            return JSON.stringify(doc);
        });

        const records = {A: {one: group([product]), two: group([])}, B: {one: group([signal])}};
        const load = (g, s) => loadParentEvidence(g, s, 1,
            async (groupId, stepId) => JSON.stringify(records[groupId]?.[stepId]));
        const [first, second, otherStep] = await Promise.all([
            load('A', 'one'), load('B', 'one'), load('A', 'two')
        ]);
        assert.equal(otherStep.size, 0);
        assert.equal(await load("A", "missing"), null);
        assert.deepEqual(first.get(2), product);
        assert.deepEqual(second.get(2), signal);
        assert.equal(first.get(3), undefined);
        assert.equal((await read(group([]))).size, 0);

        for (const text of [null, undefined, '', '{', 'null']) {
            assert.equal(await loadParentEvidence("A", "one", 1, async () => text), null);
        }
        assert.equal(await loadParentEvidence("A", "one", 1, async () => {throw Error('Missing')}), null);
        for (const doc of [
            {...group([signal]), schema:'tp-evidence/2'},
            {...group([signal]), parent_row:3},
            group({}), group([null]), group([signal, product]),
            group([{...signal, id:1}]), group([{...signal, id:'2'}]),
            group([{...signal, observed_delta_mz:null}])
        ]) assert.equal(await read(doc), null);
    """)


def test_evidence_port_is_scoped_to_the_producing_activity():
    """A missing sibling must not borrow evidence from another group or step."""
    subprocess.run(["node", "--input-type=module"], cwd=Path(__file__).resolve().parents[1],
                   check=True, text=True, input="""
        import assert from 'node:assert/strict';
        import {loadParentEvidence} from './flow/lazy/parent-evidence.js';

        const payload = JSON.stringify({schema:'tp-evidence/1', parent_row:1,
            rows:[{id:2, observed_delta_mz:0, parent:null, hypothesis:null, why:null, site:null}]});
        function fixture(group, producer) {
            const activity = {}, entity = {}, files = new Map();
            for (const id of ['first', 'second']) {
                const generated = [id + '.figure'];
                entity[id + '.figure'] = {label:'diagram'};
                if (producer === id) {
                    generated.push(id + '.evidence');
                    entity[id + '.evidence'] = {label:'opaque-output'};
                    files.set('opaque-output', payload);
                }
                activity[id] = {step:'tp.scheme@1', generated};
            }
            return {group, files, record:{prov:JSON.stringify({schema:'prov/1', activity, entity})}};
        }
        const groups = [fixture('A', 'first'), fixture('B', 'second'), fixture('C', null)];
        const read = async (group, instance) => {
            const {activity, entity} = JSON.parse(group.record.prov);
            const key = instance + '.evidence';
            if (!activity[instance]?.generated.includes(key)) return null;
            return group.files.get(entity[key].label);
        };
        const load = (group, step) => loadParentEvidence(group, step, 1, read);
        const results = await Promise.all(groups.flatMap(g => [load(g,'first'), load(g,'second')]));
        assert.deepEqual(results.map(rows => rows?.get(2)?.id ?? null), [2,null,null,2,null,null]);
        groups[0].files.clear();
        assert.equal(await load(groups[0], 'first'), null);
        assert.equal((await load(groups[1], 'second')).get(2).site, null);
    """)
