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
