using System;
using Microsoft.UI.Xaml.Controls;
using uniffi.xat_core;
using Windows.ApplicationModel.DataTransfer;
using Xat.ViewModels;

namespace Xat.Views;

/// <summary>The menu of a message: what can be done with it. `react` lets the user choose an emoji, and `delete` asks before doing it.</summary>
sealed class MessageMenu(MainViewModel model, MessageRow message, Action react, Action delete)
{
    readonly MenuFlyout _menu = new();

    public MenuFlyout Build()
    {
        if (message.CanReply) Add(Texts.T(TextKey.Reply), Glyphs.Reply, () => model.Composer.StartReply(message.Item));
        if (message.CanReact) Add(Texts.T(TextKey.ReactEllipsis), Glyphs.React, react);
        if (message.TranscribeLabel is string label) Add(label, Glyphs.Transcribe, () => model.Files.Transcribe(message));
        if (message.TextToCopy.Length > 0) Add(Texts.T(TextKey.Copy), Glyphs.Copy, Copy);
        if (message.Item.CanEdit) Add(Texts.T(TextKey.Edit), Glyphs.Edit, () => model.Composer.StartEdit(message.Item));
        if (_menu.Items.Count > 0) _menu.Items.Add(new MenuFlyoutSeparator());
        Add(Texts.T(TextKey.Delete), Glyphs.Delete, delete);
        return _menu;
    }

    void Add(string text, string glyph, Action action)
    {
        var item = new MenuFlyoutItem { Text = text, Icon = new FontIcon { Glyph = glyph } };
        item.Click += (_, _) => action();
        _menu.Items.Add(item);
    }

    void Copy()
    {
        var package = new DataPackage();
        package.SetText(message.TextToCopy);
        Clipboard.SetContent(package);
    }
}
