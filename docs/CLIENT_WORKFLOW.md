# Small-gig and payment workflow

Orrery is a development workstation, not a payment processor. It does not collect money, store payment credentials, or move funds. This playbook keeps small software jobs organized while leaving the actual payment to a verified provider chosen by the maintainer.

## A simple client flow

1. **Intake:** record the problem, desired result, deadline, and available assets. Use [templates/CLIENT_BRIEF.md](../templates/CLIENT_BRIEF.md).
2. **Scope:** define what is included, what is excluded, how completion will be checked, and how many revision rounds are included.
3. **Quote:** send a written price, delivery date, and payment schedule. Do not begin custom work until the client accepts the scope in writing.
4. **Payment:** issue an invoice or payment link from the provider's official dashboard. Verify the provider's current fees, payout timing, identity requirements, and eligibility before using it.
5. **Build:** keep code in a dedicated repository, use issues for tasks, and make small commits.
6. **Acceptance:** demonstrate the agreed result and record client approval.
7. **Handoff:** provide source code, setup instructions, and a brief support window if it was part of the quote. Close the issue and archive the invoice.

For larger jobs, split delivery into clearly defined milestones. A small fixed-scope task can use one invoice. Choose terms before work begins and put them in writing.

## Payment safety

- Use one legitimate payment provider with an account you control and have verified.
- Never ask a client to send card numbers, bank logins, passwords, or identity documents through GitHub, Discord, email, or chat.
- Never place payment credentials, customer financial data, or private client material in a public repository.
- Confirm that a payment is actually settled in the provider dashboard before treating it as paid. A screenshot or a message from the client is not proof of settlement.
- Do not promise refunds, payout timing, or fee amounts without checking the provider's current terms.
- Keep business income, platform fees, refunds, and expenses in a simple ledger and retain invoices and receipts.

## Reusable templates

- [Client brief and scope](../templates/CLIENT_BRIEF.md)
- [Invoice template](../templates/INVOICE.md)

The invoice template intentionally uses a placeholder for the official payment link. Do not publish or invent a payment handle. Add a real payment link only after the account and payout route are ready.

## Sustainable open-source funding

Keep the core workstation free and useful. When a real funding channel is configured, add its verified link through GitHub's funding metadata and the README. Possible channels include recurring sponsorship, one-time donations, paid setup help, and clearly scoped customization work. Do not create a paid tier that withholds security fixes or makes a basic install unusable.

For a future billing integration, start with hosted payment links and provider-managed checkout. Do not store or process raw card data in Orrery. The provider, account, fees, and payout route must be selected and approved before any integration is enabled.
