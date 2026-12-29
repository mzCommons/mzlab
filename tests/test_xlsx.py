"""The home-made .xlsx writer (mzlab/web/xlsx.js): build a workbook with node, read it back with zipfile + XML and openpyxl."""
import json
import re
import shutil
import subprocess
import zipfile
import xml.etree.ElementTree as ET
from pathlib import Path

import pytest

JS = Path(__file__).resolve().parent.parent / "mzlab" / "web" / "xlsx.js"
NS = {"m": "http://schemas.openxmlformats.org/spreadsheetml/2006/main"}
pytestmark = pytest.mark.skipif(shutil.which("node") is None, reason="node is not installed")


def build(tmp_path):
    out = tmp_path / "t.xlsx"
    code = f"""const x=require({str(JS)!r});
x.xlsxBuild([{{name:"Dati: 1/2 [prova]",head:["RT (min)","Intensità (cps)","Nome"],rows:[[1.5,3400.25,"a & b <c>"],[2,null,"  spazi  "],[NaN,1e-7,{{v:"grassetto",b:true}}]]}},
 {{name:"Dati: 1/2 [prova]",rows:[[{{v:"Pendenza",b:true}},123456789.123]]}}]).then(u8=>require("fs").writeFileSync({str(out)!r},u8));"""
    subprocess.run(["node", "-e", code], check=True)
    return out


def test_xlsx_zip_and_cells(tmp_path):
    f = build(tmp_path)
    z = zipfile.ZipFile(f)
    assert z.testzip() is None                                   # CRC32 of every part is right
    assert z.getinfo("xl/worksheets/sheet1.xml").compress_type == zipfile.ZIP_DEFLATED
    assert {"[Content_Types].xml", "_rels/.rels", "xl/workbook.xml", "xl/styles.xml", "xl/worksheets/sheet1.xml", "xl/worksheets/sheet2.xml"} <= set(z.namelist())
    names = re.findall(r'<sheet name="([^"]*)"', z.read("xl/workbook.xml").decode())
    assert names == ["Dati- 1-2 -prova-", "Dati- 1-2 -prova-_2"]      # forbidden characters replaced, names unique
    root = ET.fromstring(z.read("xl/worksheets/sheet1.xml"))
    cells = {c.get("r"): c for c in root.iter("{%s}c" % NS["m"])}
    assert cells["A2"].find("m:v", NS).text == "1.5" and cells["A2"].get("t") is None   # number, not text
    assert cells["B2"].find("m:v", NS).text == "3400.25"
    assert "".join(cells["C2"].itertext()) == "a & b <c>"           # escaped in the XML, intact when read
    assert "B3" not in cells and "A4" not in cells                  # null and NaN: empty cells
    assert cells["B4"].find("m:v", NS).text == "1e-7"
    assert cells["A1"].get("s") == "1" and cells["C4"].get("s") == "1"   # bold header and bold cell


def test_xlsx_openpyxl_reads_it(tmp_path):
    import openpyxl  # in the `test` extra: a reader that is not ours must always run
    ws = openpyxl.load_workbook(build(tmp_path)).worksheets[0]
    assert ws["A1"].value == "RT (min)" and ws["A1"].font.b and ws["A2"].value == 1.5 and ws["B2"].value == 3400.25
    assert ws["C3"].value == "  spazi  " and ws["B4"].value == pytest.approx(1e-7)
    assert openpyxl.load_workbook(build(tmp_path)).worksheets[1]["B1"].value == pytest.approx(123456789.123)


def node(code):
    return subprocess.run(["node", "-e", f"const x=require({str(JS)!r});{code}"], check=True, capture_output=True, encoding="utf-8").stdout


def sheet_xml(tmp_path, sheet_js, n=1):
    out = tmp_path / "s.xlsx"
    node(f"x.xlsxBuild([{sheet_js}]).then(b=>require('fs').writeFileSync({str(out)!r},b))")
    return zipfile.ZipFile(out).read(f"xl/worksheets/sheet{n}.xml").decode()


def test_crc32_known_vector():
    assert node("console.log(x.xlsxCrc32(new TextEncoder().encode('123456789')))").strip() == str(0xCBF43926)


def test_header_frozen_and_widths(tmp_path):
    xml = sheet_xml(tmp_path, '{name:"a",head:["x","y"],rows:[["corto",1]],widths:[7,33]}')
    assert 'state="frozen"' in xml and 'ySplit="1"' in xml
    assert re.findall(r'<col min="(\d)" max="\d" width="([\d.]+)"', xml) == [("1", "7"), ("2", "33")]
    plain = sheet_xml(tmp_path, '{name:"a",rows:[["x".repeat(200),1]]}')
    assert 'state="frozen"' not in plain
    w = [float(v) for v in re.findall(r'width="([\d.]+)"', plain)]
    assert w == [60, 12]                                         # automatic width: capped at 60, numbers 12


def test_sheet_names_and_text_cleanup(tmp_path):
    out = tmp_path / "n.xlsx"
    node(f"""x.xlsxBuild([{{rows:[["a\\u0001b\\nc"]]}},{{name:"x".repeat(40),rows:[]}},{{name:"x".repeat(40),rows:[]}},{{name:"X",rows:[]}},{{name:"x",rows:[]}}]).then(b=>require('fs').writeFileSync({str(out)!r},b))""")
    z = zipfile.ZipFile(out)
    names = re.findall(r'<sheet name="([^"]*)"', z.read("xl/workbook.xml").decode())
    assert names[0] == "Foglio1" and names[1] == "x" * 31 and names[2] == "x" * 29 + "_2"
    assert len({n.lower() for n in names}) == 5 and all(len(n) <= 31 for n in names)
    xml = z.read("xl/worksheets/sheet1.xml").decode()
    assert "\x01" not in xml and 'xml:space="preserve"' in xml and ">ab\nc<" in xml


def test_dlx_completes_the_extension():
    code = "const calls=[];global.dl=(n,d,m)=>calls.push([n,d.constructor.name,m]);" \
           "const fs=require('fs');const src=fs.readFileSync(" + repr(str(JS)) + ",'utf8');" \
           "(0,eval)(src+';globalThis.dlx=dlx');(async()=>{await dlx('r',[{name:'a',rows:[[1]]}],false);await dlx('r.XLSX',[{name:'a',rows:[]}],false);console.log(JSON.stringify(calls))})()"
    calls = json.loads(subprocess.run(["node", "-e", code], check=True, capture_output=True, encoding="utf-8").stdout)
    mime = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
    assert calls == [["r.xlsx", "Uint8Array", mime], ["r.XLSX", "Uint8Array", mime]]


def csv(opts):
    code = f"""const x=require({str(JS)!r});
process.stdout.write(x.csvBuild({{head:["RT","Nome; con punto e virgola","Q1"],rows:[[1.5,"a,b",123.456789012345],[2,"ok",null]]}}{opts}))"""
    return subprocess.run(["node", "-e", code], check=True, capture_output=True, encoding="utf-8").stdout


def test_csv_english_is_comma_and_point():
    assert csv("") == 'RT,Nome; con punto e virgola,Q1\n1.5,"a,b",123.456789012345\n2,ok,\n'


def test_csv_italian_is_semicolon_and_decimal_comma_with_full_precision():
    assert csv(", {sep: ';', dec: ','}") == 'RT;"Nome; con punto e virgola";Q1\n1,5;a,b;123,456789012345\n2;ok;\n'


def test_csv_text_that_a_spreadsheet_runs_as_a_formula_gets_a_quote():
    code = f"""const x=require({str(JS)!r});
process.stdout.write(x.csvBuild({{rows:[["=1+1","+x","@SUM(A1)","-cmd","(-)-epicatechin","2-chlorophenol","-0.5","+"],[-3,"\\tx","'=a",5,null,"-1e-3","-","x"]]}}))"""
    out = subprocess.run(["node", "-e", code], check=True, capture_output=True, encoding="utf-8").stdout
    assert out == "'=1+1,'+x,'@SUM(A1),'-cmd,(-)-epicatechin,2-chlorophenol,-0.5,+\n-3,'\tx,'=a,5,,-1e-3,-,x\n"


def test_a_text_longer_than_a_cell_is_cut_and_says_so(tmp_path):
    import openpyxl
    out = tmp_path / "long.xlsx"
    code = f"""const x=require({str(JS)!r});
x.xlsxBuild([{{name:"a",rows:[["b".repeat(32767),"b".repeat(32768),"\\u{{1f9ea}}".repeat(20000)]]}}]).then(b=>require("fs").writeFileSync({str(out)!r},b));"""
    subprocess.run(["node", "-e", code], check=True)
    full, cut, wide = (c.value for c in next(openpyxl.load_workbook(out).worksheets[0].iter_rows()))
    assert full == "b" * 32767                                    # the most Excel reads in a cell
    assert cut == "b" * 32758 + "... (cut)"
    assert wide == "\U0001f9ea" * 16379 + "... (cut)"             # two UTF-16 units each: never half of one


def test_a_table_is_small_and_a_zip_gives_back_every_byte(tmp_path):
    rows = "Array.from({length:3000},(_,i)=>[i,100+i*0.0137,i%7?'detected':'absent',i*31.7])"
    small, plain = tmp_path / "small.xlsx", tmp_path / "plain.xlsx"
    node(f"""const w=(f,b)=>require('fs').writeFileSync(f,b),s=[{{name:"a",head:["ID","m/z","State","Area"],rows:{rows}}}];
(async()=>{{w({str(small)!r},await x.xlsxBuild(s));globalThis.CompressionStream=undefined;w({str(plain)!r},await x.xlsxBuild(s));}})()""")
    a, b = zipfile.ZipFile(small), zipfile.ZipFile(plain)
    assert a.testzip() is None and b.testzip() is None and a.namelist() == b.namelist()
    assert all(a.read(n) == b.read(n) for n in a.namelist())       # without the stream of the browser: stored, same parts
    assert {i.compress_type for i in b.infolist()} == {zipfile.ZIP_STORED}
    assert small.stat().st_size * 4 < plain.stat().st_size
    out = tmp_path / "z.zip"
    node(f"""x.zipPack([["empty.txt",new Uint8Array(0)],["noise.bin",require('crypto').randomBytes(5000)],["ms2.mgf",new TextEncoder().encode("BEGIN IONS\\n".repeat(500))]])
.then(b=>require('fs').writeFileSync({str(out)!r},b))""")
    z = zipfile.ZipFile(out)
    assert z.testzip() is None and [i.compress_type for i in z.infolist()] == [0, 0, 8]    # what does not shrink is stored
    assert z.read("empty.txt") == b"" and len(z.read("noise.bin")) == 5000 and z.read("ms2.mgf") == b"BEGIN IONS\n" * 500
