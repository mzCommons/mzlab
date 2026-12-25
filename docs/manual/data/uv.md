# UV detector (DAD)

Many LC-MS files also hold the trace of a UV detector. A diode array detector (DAD, also called PDA) records a whole UV spectrum at every time point. mzLab opens it next to the MS data.

Two names appear in the panels:

- TWC is the total wavelength chromatogram: the sum of all wavelengths at each time.
- XWC is the extracted wavelength chromatogram: the mean of a band, for example 252 to 256 nm.

## Which files

mzLab reads the full UV spectra of SCIEX `.wiff` files with a DAD, Thermo `.raw` files, Waters `.raw` folders, Shimadzu `.lcd` files with a PDA, Agilent `.D` folders (ChemStation `dad1.uv`, MassHunter `DAD1.sd` and `DAD1.sp`) and mzML files that contain them. From Agilent MassHunter `.d` folders it reads the single wavelengths the instrument saved, not the spectra. Some mzML files hold only single UV traces: without the spectra there is no XWC, UV spectrum or map.

## Open the UV trace

1. Open the menu with the name of the trace in the header of a chromatogram panel.
2. Under "UV/Vis", choose "DAD (TWC)".

Single UV channels saved by the instrument are in the same menu, under "UV/Vis". Other detectors (fluorescence, charged aerosol, a signal wired to the mass spectrometer) are under "Instrument". You can integrate them all: the area is in the unit of the channel, for example mAU·s.

In MRM and SIM files the same choice is in the menu of the transitions or ions, and the UV trace opens in a panel below them. To draw the TWC over the MRM traces instead, right click and choose "More panel actions ▸ TWC". Its axis is on the right.

## One wavelength

Press "XWC" in the bar of the panel. mzLab proposes a band around the absorption maximum of the tallest UV peak and opens its trace. To choose the band yourself, press the arrow next to "XWC", type "λ (nm)" and "Bandwidth (nm)", then press "Extract". Shift + "Extract" adds the band to the panel you already have.

An XWC is integrated like an XIC, with the area in mAU·s: see [Peak integration](integration.md). The TWC adds up all wavelengths, so mzLab asks to extract an XWC first.

## UV spectrum

Double click on the UV trace, or right click and choose "UV spectrum at RT". The spectrum shows absorbance against wavelength and labels its maximum. It moves with the cursor of the trace; the label "← panel 1" names the panel it follows. Click the label to follow another trace or to fix the spectrum.

- Drag over a peak, then right click and choose "Mean UV spectrum of selection" for the average.
- Double click on the UV spectrum to open the trace at that wavelength.

The UV cell and the mass spectrometer are at different points of the tubing, so the same compound arrives at two slightly different times. "Align DAD and mass" takes this delay into account: tick it in "Display options" of a UV trace, or under "More panel actions" in the right-click menu of an MRM panel. Chromatograms of the same view with "Link zoom across charts" on share the delay: change it in one panel and the others follow.

## Peak purity

Drag over a UV peak, right click and choose "UV peak purity". mzLab compares each spectrum of the peak with the one at the top. It draws the angle between them and the angle that noise alone would give. Spectra over that line suggest a second compound under the peak. Two compounds with the same UV spectrum look pure here, and a saturated detector can make a pure peak look mixed.

## Map

Open a [map](map.md) with "+ RT-m/z map" and set the menu in its header to "DAD (TWC)". The map now has wavelength in place of m/z. With "sight" on, the UV spectrum at the cursor is on the right and the trace at that wavelength is below. In "Options", "strips" switches them to the mass spectrum and the TIC at the same time. The "Background correction" button subtracts another file ("Subtract file").

## From the command line

| Command | Answer |
|---|---|
| `mzlab-cli dad peaks FILE` | the UV peaks, each with its maximum and the strongest ions at that time |
| `mzlab-cli dad spectrum FILE --rt 5.2` | the UV spectrum at 5.2 min |
| `mzlab-cli dad trace FILE --nm 254 --format csv` | the trace at 254 nm |
| `mzlab-cli dad purity FILE --rt 5.0,5.4` | the peak purity |
| `mzlab-cli dad delay FILE` | the delay between UV and MS, with the peaks behind it |

`dad peaks` applies the estimated delay and prints it; `--offset 0` turns it off. All options are in the [`dad` reference](../cli/ref-dad.md).
