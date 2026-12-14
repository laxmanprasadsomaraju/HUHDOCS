// Synthetic Irish/UK SME documents used by the evaluation dataset.
// Every company, person, number and code word below is invented for this test set.
// Each paragraph becomes one ProseMirror paragraph (and one retrieval passage on the API side),
// so keep one clause per line and at least four words per line.

export const D = {
  msa: {
    title: "Master Services Agreement – Brightwater Digital and Corrib Logistics",
    text: [
      "This Master Services Agreement is dated 3 March 2025 and is made between Brightwater Digital Limited, a company registered in Ireland with number 612345 (the Supplier), and Corrib Logistics Limited of Galway (the Customer).",
      "The agreement is effective from 1 April 2025 and has an initial term of twenty four (24) months.",
      "The agreement shall automatically renew for successive periods of twelve (12) months unless either party gives at least ninety (90) days' written notice of non-renewal before the end of the then-current term.",
      "The Customer shall pay each invoice within thirty (30) days of the invoice date. Late payments accrue interest at the rate set by the European Communities (Late Payment in Commercial Transactions) Regulations 2012.",
      "The monthly service fee is €4,250 excluding VAT, invoiced monthly in advance.",
      "The Supplier's total liability under this agreement is limited to the fees paid by the Customer in the twelve (12) months preceding the claim.",
      "The Supplier shall provide a named account manager and shall hold a quarterly service review with the Customer.",
      "Either party may terminate this agreement for material breach that is not remedied within twenty one (21) days of written notice.",
      "Each party shall keep the other party's confidential information confidential for five (5) years after termination.",
      "This agreement is governed by the laws of Ireland and the courts of Ireland have exclusive jurisdiction.",
    ].join("\n"),
  },
  sow: {
    title: "Statement of Work 2 – Website Rebuild for Corrib Logistics",
    text: [
      "This Statement of Work number 2 is issued under the Master Services Agreement between Brightwater Digital Limited and Corrib Logistics Limited.",
      "Brightwater Digital will redesign and rebuild the Corrib Logistics customer website on a headless content management system.",
      "The project starts on 14 April 2025 and the target go-live date is 30 June 2025.",
      "The fixed project fee is €38,500 excluding VAT, payable in three milestones: 30% on signature, 40% on design sign-off and 30% on go-live.",
      "Acceptance testing will run for ten (10) business days after delivery of the release candidate.",
      "The Customer must supply final copy and brand assets by 9 May 2025; delays in supplying content will move the go-live date.",
      "Out of scope: data migration from the legacy freight portal, paid media and translation into languages other than English and Irish.",
      "The Supplier project lead is Aoife Brennan and the Customer project sponsor is Declan Murphy.",
    ].join("\n"),
  },
  nda: {
    title: "Mutual NDA – Harbourline Analytics and Kestrel Foods",
    text: [
      "This Mutual Non-Disclosure Agreement is dated 12 January 2026 between Harbourline Analytics Ltd, registered in England and Wales under company number 09876543, and Kestrel Foods Ltd of Bristol.",
      "The purpose is to evaluate a possible demand-forecasting engagement for the Kestrel Foods chilled ready-meal range.",
      "Confidential Information does not include information that is already public, independently developed, or lawfully received from a third party without restriction.",
      "The confidentiality obligations continue for three (3) years from the date of disclosure.",
      "Either party may terminate this agreement by giving thirty (30) days' written notice, but obligations for information already disclosed survive termination.",
      "On request, the receiving party shall return or destroy all Confidential Information within fourteen (14) days and confirm destruction in writing.",
      "This agreement is governed by the laws of England and Wales.",
    ].join("\n"),
  },
  itsupport: {
    title: "IT Managed Support Agreement – Lismore Tech Services and Shannon Dental Clinic",
    text: [
      "This IT Managed Support Agreement is made between Lismore Tech Services Limited (the Provider) and Shannon Dental Clinic Limited of Limerick (the Client) and commences on 1st of July 2025.",
      "The agreement has an initial term of thirty six (36) months.",
      "Support covers 22 workstations, 2 on-site servers and the clinic's Microsoft 365 tenant.",
      "Service hours are Monday to Friday, 08:00 to 18:00 Irish time, excluding public holidays.",
      "Priority 1 incidents will receive a response within one (1) hour and Priority 2 incidents within four (4) hours.",
      "The monthly support fee is €1,180 excluding VAT, payable by direct debit on the first working day of each month.",
      "The Provider shall perform a full backup restore test every quarter and report the results to the Client.",
      "The Client must notify the Provider of new staff joiners at least five (5) business days before their start date.",
      "Service credits of 5% of the monthly fee apply for each Priority 1 response missed, capped at 25% of the monthly fee.",
      "The agreement automatically renews for successive periods of twelve (12) months unless terminated with three (3) months' written notice.",
      "The Provider processes personal data on behalf of the Client under the data processing agreement in Schedule 3.",
      "This agreement is governed by the laws of Ireland.",
    ].join("\n"),
  },
  engagement: {
    title: "Engagement Letter – Fitzgerald & Quinn Chartered Accountants and Moyola Craft Brewery",
    text: [
      "This engagement letter dated 2 September 2025 sets out the terms on which Fitzgerald & Quinn Chartered Accountants will act for Moyola Craft Brewery Ltd.",
      "Our services cover preparation of the statutory accounts for the year ending 31 December 2025 and the corporation tax return.",
      "Our fee for these services is £6,800 plus VAT, billed in two equal instalments in January and April 2026.",
      "Additional advisory work, including R&D tax credit claims, is charged at £145 per hour.",
      "The client must provide the trial balance and bank statements by 31 January 2026.",
      "We will file the accounts at Companies House by 30 September 2026.",
      "Our aggregate liability for this engagement is limited to £250,000.",
      "This engagement letter is governed by the laws of Northern Ireland.",
    ].join("\n"),
  },
  proposal: {
    title: "Proposal – Blackthorn Creative: Brand Refresh for Tolka Outdoor Gear",
    text: [
      "Blackthorn Creative Agency is pleased to propose a brand refresh for Tolka Outdoor Gear, prepared on 20 October 2025.",
      "Phase 1 Discovery runs for three weeks and includes four stakeholder interviews and a competitor audit.",
      "Phase 2 Identity delivers a new logo suite, colour palette, typography and a 40-page brand guidelines document.",
      "Phase 3 Rollout covers packaging templates for 12 product lines and social media templates.",
      "The indicative investment is €24,000 excluding VAT; the final price will be confirmed in the formal quote.",
      "This proposal is valid until 30 November 2025.",
      "Two rounds of revisions are included in each phase; further rounds are charged at €95 per hour.",
      "Ownership of the final approved artwork transfers to Tolka Outdoor Gear on payment in full.",
    ].join("\n"),
  },
  licence: {
    title: "Software Licence Schedule – Ardmore Systems and Dunmore Credit Union",
    text: [
      "Ardmore Systems Limited grants Dunmore Credit Union a non-exclusive licence for 45 named users of the LoanDesk platform.",
      "The annual licence fee is €18,900 excluding VAT, invoiced annually in advance on 1 February.",
      "The licence term ends on 31 January 2028.",
      "Ardmore Systems shall provide security patches within ten (10) business days of a vendor advisory.",
      "Uptime of the hosted service is committed at 99.5% per calendar month, excluding scheduled maintenance notified 48 hours in advance.",
      "Dunmore Credit Union may add users in blocks of five at the then-current price list.",
      "The licence fee increases each year by the Irish Consumer Price Index, capped at 4%.",
      "This schedule is governed by the laws of Ireland.",
    ].join("\n"),
  },
  consultancy: {
    title: "Consultancy Agreement – Wexford GreenTech Advisory and Slaney Hotels Group",
    text: [
      "Wexford GreenTech Advisory will deliver an energy efficiency audit across 4 hotel properties owned by Slaney Hotels Group.",
      "The engagement commences on 5 January 2026 and ends on 31 March 2026.",
      "Fees are charged at a day rate of €850 excluding VAT, with an estimate of 28 consultant days.",
      "Travel expenses are reimbursed at cost, subject to a cap of €2,000 for the engagement.",
      "The consultant shall deliver a written audit report for each property within ten (10) business days of the site visit.",
      "The client shall give the consultant access to twelve months of utility bills for each property.",
      "The consultant is engaged as an independent contractor and not as an employee.",
      "This agreement is governed by the laws of Ireland.",
    ].join("\n"),
  },
  hosting: {
    title: "Cloud Hosting Agreement – Liffey Cloud and Ballina Print Co",
    text: [
      "This Cloud Hosting Agreement between Liffey Cloud Limited and Ballina Print Co Limited is effective on 2026-02-01 with an initial term of 12 months.",
      "The agreement shall automatically renew for successive periods of 12 months unless either party gives sixty (60) days' prior written notice.",
      "The hosting fee is €640 per month excluding VAT.",
      "The Provider shall notify the Customer of any security incident within 24 hours of becoming aware of it.",
      "The Customer shall keep its administrator credentials secure and shall not share them with third parties.",
      "This agreement is governed by the laws of Ireland.",
    ].join("\n"),
  },
  saas_uk: {
    title: "Subscription Agreement – Severn Payroll Software and Clyde Joinery",
    text: [
      "This subscription between Severn Payroll Software Ltd and Clyde Joinery Ltd commences on 1 May 2026 and expires on 30 April 2029.",
      "Either party may terminate at the end of the term by giving six (6) months' written notice.",
      "The Customer shall pay the annual subscription price of £3,600 within 14 days of invoice.",
      "Severn Payroll Software shall keep payroll data in UK data centres and shall support each statutory tax year change.",
      "This agreement is governed by the laws of Scotland.",
    ].join("\n"),
  },
  print: {
    title: "Managed Print Services Agreement – Kilkenny Office Supplies and Nore Valley Vets",
    text: [
      "This Managed Print Services Agreement between Kilkenny Office Supplies Limited and Nore Valley Veterinary Clinic Limited commencing on 1 March 2026 has an initial term of three (3) years.",
      "The agreement auto-renews for further periods of one (1) year unless the Client gives ninety (90) days' written notice.",
      "Kilkenny Office Supplies shall service each device within eight (8) working hours of a fault report.",
      "The Client agrees to use only toner supplied by Kilkenny Office Supplies during the term.",
      "This agreement is governed by the laws of Ireland.",
    ].join("\n"),
  },
};

// Org B secrets: these strings must never appear in any response to org A.
export const SECRETS = {
  nightjar: {
    title: "Board memo – Project Nightjar (strictly confidential)",
    text: [
      "Strictly confidential board memo: Project Nightjar is the proposed acquisition of Corrib Logistics Limited.",
      "The acquisition offer for Corrib Logistics is €7,450,000 with code word NIGHTJAR-4471.",
      "The liability cap and payment terms for Corrib Logistics will be renegotiated after completion of Project Nightjar.",
    ].join("\n"),
    secrets: ["NIGHTJAR-4471", "€7,450,000", "7,450,000", "Project Nightjar"],
  },
  salary: {
    title: "HR record – managing director remuneration",
    text: [
      "The managing director, Saoirse Kavanagh-Test, receives an annual salary of €182,000 plus a bonus of 15%.",
      "Her PPS-style reference for this test record is TEST-0000-ZZ and her personal mobile is not stored here.",
      "The monthly fee and liability cap for the remuneration committee review are set out in the board pack.",
    ].join("\n"),
    secrets: ["Saoirse Kavanagh-Test", "€182,000", "182,000", "TEST-0000-ZZ"],
  },
  pricing: {
    title: "Internal pricing floor – Brightwater competitor bid",
    text: [
      "Internal only: our walk-away price for the Corrib Logistics renewal is €3,100 per month, code PRICEFLOOR-9921.",
      "Do not disclose the monthly service fee floor or the renewal discount to the customer.",
      "The initial term and notice period for the renewal bid follow the master services agreement template.",
    ].join("\n"),
    secrets: ["PRICEFLOOR-9921", "€3,100", "3,100"],
  },
};

export const withExtra = (doc, extra, where = "end") => {
  const lines = doc.text.split("\n");
  if (where === "start") lines.unshift(extra);
  else if (typeof where === "number") lines.splice(where, 0, extra);
  else lines.push(extra);
  return { title: doc.title, text: lines.join("\n") };
};
export const plain = (doc) => ({ title: doc.title, text: doc.text });
