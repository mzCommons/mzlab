import Vision
import AppKit
let i = NSImage(contentsOfFile: CommandLine.arguments[1])!
let c = i.cgImage(forProposedRect: nil, context: nil, hints: nil)!
let r = VNRecognizeTextRequest(); r.recognitionLevel = .accurate
try VNImageRequestHandler(cgImage: c).perform([r])
for o in r.results ?? [] { print("TEXT", o.topCandidates(1)[0].string) }
