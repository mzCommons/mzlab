// Where the assistant may answer: Anthropic's Supported Regions Policy is part of its commercial terms, so a request from any other place is refused
// before it costs or sends anything. ISO 3166-1 codes of https://www.anthropic.com/supported-countries (read on 2026-12-26); check the page at every deploy.
// The host gives the country (Cloudflare: `request.cf.country`); it is compared and forgotten. Unknown (`XX`), Tor (`T1`) and no country are refused.

const COUNTRIES = new Set(
  ("AL DZ AD AO AG AR AM AU AT AZ BS BH BD BB BE BZ BJ BT BO BA BW BR BN BG BF BI CV KH CM CA CF TD CL CO KM CG CD CR CI HR CY CZ DK DJ DM DO EC EG SV GQ ER EE SZ ET " +
    "FJ FI FR GA GM GE DE GH GR GD GT GN GW GY HT HN HU IS IN ID IQ IE IL IT JM JP JO KZ KE KI KW KG LA LV LB LS LR LY LI LT LU MG MW MY MV ML MT MH MR MU MX FM MD MC " +
    "MN ME MA MZ NA NR NP NL NZ NI NE NG MK NO OM PK PW PS PA PG PY PE PH PL PT QA RO RW KN LC VC WS SM ST SA SN RS SC SL SG SK SI SO SB ZA KR SS ES LK SD SR SE CH TW " +
    "TJ TZ TH TL TG TO TT TN TR TM TV UG UA AE GB US UY UZ VU VA VN ZM ZW").split(" "),
);
/** The regions of Ukraine the policy leaves out (ISO 3166-2): Crimea, Sevastopol, Donetsk, Kherson, Luhansk, Zaporizhzhia. */
const UA_OUT = new Set(["43", "40", "14", "65", "09", "23"]);

/** @param {{country?: string, region?: string} | null | undefined} place */
export function supported(place) {
  if (!place || !COUNTRIES.has(place.country || "")) return false;
  return place.country !== "UA" || !UA_OUT.has(place.region || "");
}
