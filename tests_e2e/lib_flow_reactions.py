"""The reactions of the molecule in Flow, as e2e_flow_button.py checks them: Degradation with the boxes of the water, and Metabolism."""
from playwright.sync_api import expect

BASE = "photocatalysis+nitrate_photolysis"


def check_reactions(pg, modal):
    """What the page asks for (`window.asked.tp.profile`) for each choice; the default asks for nothing."""
    water, ozone = modal.locator(".flow-water"), modal.get_by_label("Ozone")
    asked = lambda profile: pg.wait_for_function("p => window.asked.tp.profile === p", arg=profile)  # noqa: E731
    for label, profile in [("Nitrate or nitrite", BASE), ("Chlorine or bromide", BASE + "+chlorination"), ("Ozone", BASE + "+chlorination+ozonation")]:
        modal.get_by_label(label).check()
        asked(profile)
    modal.get_by_label("Nitrate or nitrite").uncheck()
    asked("photocatalysis+chlorination+ozonation")
    modal.get_by_label("Metabolism", exact=True).check()
    asked("metabolism_I_II")
    expect(ozone).to_be_disabled()
    assert water.get_attribute("title") == "Only for a degradation."
    modal.get_by_label("Degradation", exact=True).check()
    expect(ozone).to_be_enabled()
    asked("photocatalysis+chlorination+ozonation")
    modal.get_by_label("Chlorine or bromide").uncheck()
    ozone.uncheck()
    pg.wait_for_function("!('profile' in window.asked.tp)")
    check_chromatography(pg, modal)


def check_chromatography(pg, modal):
    """The phase and the column of the runs: nothing is asked at Auto with no name; a choice goes as it is and Auto takes it back."""
    phase, column = modal.get_by_label("Phase"), modal.get_by_label("Column", exact=True)
    pg.wait_for_function("!('phase' in window.asked.tp) && !('column' in window.asked.tp)")
    phase.select_option("hilic")
    pg.wait_for_function("window.asked.tp.phase === 'hilic'")
    column.fill(" ZIC-HILIC 150 mm ")
    column.dispatch_event("change")
    pg.wait_for_function("window.asked.tp.column === 'ZIC-HILIC 150 mm'")
    phase.select_option("auto")
    column.fill("")
    column.dispatch_event("change")
    pg.wait_for_function("!('phase' in window.asked.tp) && !('column' in window.asked.tp)")
