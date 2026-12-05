use super::*;

fn input(key: &str, value: &str, hint: &str) -> ViewNode {
    let mut node = ViewNode::new(Node::TextInput {
        key: key.into(),
        value: value.into(),
        hint: hint.into(),
    })
    .sized(Size::Fill(1.0), Size::Fixed(32.0));
    node.style.normal.background = Some(ColorSpec::Surface);
    node.style.normal.border_color = Some(ColorSpec::Border);
    node.style.normal.border_width = Some(1.0);
    node.style.normal.corner_radius = Some(8.0);
    node.style.padding = [6.0; 4];
    node
}

fn password_input(value: &str) -> ViewNode {
    let mut node = ViewNode::new(Node::PasswordInput {
        key: "mail-password".into(),
        value: value.into(),
        hint: "邮箱密码或应用专用密码".into(),
    })
    .sized(Size::Fill(1.0), Size::Fixed(32.0));
    node.style.normal.background = Some(ColorSpec::Surface);
    node.style.normal.border_color = Some(ColorSpec::Border);
    node.style.normal.border_width = Some(1.0);
    node.style.normal.corner_radius = Some(8.0);
    node.style.padding = [6.0; 4];
    node
}

fn account_row(mail: &MailExtension, account: &Account, unread: usize) -> ViewNode {
    let selected = mail.selected.as_ref() == Some(&account.id);
    let mut content = vec![text(
        &account.email,
        11.5,
        if selected {
            ColorSpec::Accent
        } else {
            ColorSpec::PrimaryText
        },
    )
    .sized(Size::Fill(1.0), Size::Auto)];
    if unread > 0 {
        content.push(badge(unread));
    }
    let select = ViewNode::new(Node::ActionArea {
        action: Action::Select(account.id.clone()),
        label: account.email.clone(),
        context_menu: Some(ContextMenuAction {
            title: account.email.clone(),
            label: "删除此邮箱账号".into(),
            action: Action::Custom(format!("remove-account:{}", account.id)),
        }),
        content: Box::new(ViewNode::row(
            content,
            Flow {
                gap: Some(4.0),
                align: Align::Center,
                ..Default::default()
            },
        )),
    })
    .sized(Size::Fill(1.0), Size::Fixed(34.0));
    let mut select = select;
    select.style.padding = [7.0, 8.0, 7.0, 8.0];
    select.style.normal.background = Some(if selected {
        ColorSpec::AccentSubtle
    } else {
        ColorSpec::Transparent
    });
    select.style.hovered.background = Some(ColorSpec::AccentSubtle);
    select.style.normal.corner_radius = Some(8.0);
    select
}

pub(super) fn sidebar(mail: &MailExtension) -> ViewNode {
    let rows = if mail.accounts.is_empty() {
        vec![text("添加一个 IMAP 账号", 11.0, ColorSpec::SecondaryText)]
    } else {
        mail.accounts
            .iter()
            .map(|account| {
                account_row(
                    mail,
                    account,
                    mail.mailboxes
                        .get(&account.id)
                        .map_or(0, |mailbox| mailbox.unread_count),
                )
            })
            .collect()
    };
    let scroller = ViewNode::new(Node::Scroll(
        ScrollAxes::Vertical,
        Box::new(column(rows, 5.0)),
    ))
    .sized(Size::Fill(1.0), Size::Fill(1.0));
    card(column(
        vec![
            text("账号", 11.0, ColorSpec::SecondaryText),
            scroller,
            ViewNode::subtle_button("＋ 添加账号", Action::Custom("add".into()))
                .sized(Size::Fill(1.0), Size::Fixed(30.0)),
        ],
        8.0,
    ))
    .sized(Size::Fixed(194.0), Size::Fill(1.0))
}

fn provider_button(label: &str, id: &str) -> ViewNode {
    ViewNode::subtle_button(label, Action::Select(format!("provider:{id}")))
        .sized(Size::Auto, Size::Fixed(26.0))
}

fn account_form(mail: &MailExtension) -> ViewNode {
    let provider_row = ViewNode::row(
        vec![
            provider_button("Gmail", "gmail"),
            provider_button("Outlook", "outlook"),
            provider_button("Yahoo", "yahoo"),
            provider_button("iCloud", "icloud"),
            provider_button("QQ", "qq"),
            provider_button("163", "163"),
            provider_button("126", "126"),
            provider_button("自定义", "custom"),
        ],
        Flow {
            gap: Some(5.0),
            wrap: true,
            ..Default::default()
        },
    )
    .sized(Size::Fill(1.0), Size::Auto);
    let mut dialog = column(
        vec![
            ViewNode::row(
                vec![
                    text("新增邮箱", 16.0, ColorSpec::PrimaryText).sized(Size::Fill(1.0), Size::Auto),
                    button("×", "cancel"),
                ],
                Flow { align: Align::Center, ..Default::default() },
            ).sized(Size::Fill(1.0), Size::Auto),
            text("选择服务商并填写 IMAP 登录信息", 10.5, ColorSpec::SecondaryText),
            text("邮箱服务商", 10.5, ColorSpec::SecondaryText),
            provider_row,
            text("邮箱地址", 10.5, ColorSpec::SecondaryText),
            input("mail-email", &mail.email_draft, "name@example.com"),
            text("IMAP 服务器与端口", 10.5, ColorSpec::SecondaryText),
            ViewNode::row(
                vec![
                    input("mail-server", &mail.server_draft, "IMAP 服务器"),
                    input("mail-port", &mail.port_draft, "993"),
                ],
                Flow {
                    gap: Some(7.0),
                    ..Default::default()
                },
            )
            .sized(Size::Fill(1.0), Size::Auto),
            text("应用专用密码", 10.5, ColorSpec::SecondaryText),
            password_input(&mail.password_draft),
            text(
                "使用 IMAP SSL。多数服务商需要先开启 IMAP，并填写应用专用密码；密码保存在 Peninsula 本地 Secret 文件。",
                10.0,
                ColorSpec::SecondaryText,
            ),
            ViewNode::row(
                vec![button("连接账号", "save-account"), button("取消", "cancel")],
                Flow {
                    gap: Some(7.0),
                    justify: peninsula_contracts::view::Justify::End,
                    ..Default::default()
                },
            )
            .sized(Size::Fill(1.0), Size::Auto),
        ],
        8.0,
    ).sized(Size::Fixed(430.0), Size::Auto);
    dialog.style.padding = [18.0; 4];
    dialog.style.normal.background = Some(ColorSpec::SurfaceVariant);
    dialog.style.normal.border_color = Some(ColorSpec::Border);
    dialog.style.normal.border_width = Some(1.0);
    dialog.style.normal.corner_radius = Some(12.0);
    dialog
}

pub(super) fn account_modal(base: ViewNode, mail: &MailExtension) -> ViewNode {
    let mut backdrop = ViewNode::new(Node::ActionArea {
        action: Action::Custom("cancel".into()),
        label: "关闭新增邮箱弹窗".into(),
        content: Box::new(ViewNode::new(Node::Spacer)),
        context_menu: None,
    })
    .sized(Size::Fill(1.0), Size::Fill(1.0));
    backdrop.style.normal.background = Some(ColorSpec::Rgba {
        r: 10,
        g: 13,
        b: 20,
        a: 190,
    });
    ViewNode::new(Node::Stack(
        [Align::Center; 2],
        vec![base, backdrop, account_form(mail)],
    ))
    .sized(Size::Fill(1.0), Size::Fill(1.0))
}
