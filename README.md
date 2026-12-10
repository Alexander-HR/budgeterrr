![budgeterrr banner logo](logos/budgeterrr-icons-parchment/budgeterrr-banner-parchment.png)

Budgeterrr is a yourrr program for knowing how your budget is going at a glance.

# Installing
For now installing is done by building the source with future plans to accommodate the package managers winget, homebrew and apt (see issue #36).
Install rust-lang, download all the files and run `cargo build --release` to build the .exe file.
Then you can run budgeterrr.exe

# Transactions

Create an Account to add Manual Transactions. Each Transaction has a calendar
date, a signed amount in whole krónur, and text; Transactions can be edited or
deleted and are listed newest first, one page at a time. Amounts are displayed
with periods as thousands separators, for example `1.234.567 kr.`.

# Feedback and contributions
Ay we welcome any feedback in the form of issues (https://github.com/Alexander-HR/budgeterrr/issues), but ask that before posting a new issue you search some keywords to check if your issue already exists and then you can upvote that issue instead.

If you can implement solutions to existing issues then please fork the repo, implement the solution on branch dedicated to that issue and then file a pull request (PR). It is most appreciated and probably doubles the dobloon protection possibilities of fellow budgeteerrrs.

# For developers
To open the docs, run `cargo doc --open`
