using System;
using System.Collections.Generic;
using System.Linq;
using CommunityToolkit.Mvvm.ComponentModel;
using uniffi.xat_core;

namespace Xat.ViewModels;

/// <summary>The account that is being linked, and what its channel asks for.</summary>
public sealed partial class LinkingViewModel(ICore core) : ObservableObject
{
    /// <summary>`null` when none is being linked.</summary>
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(IsActive), nameof(Title), nameof(Steps), nameof(HasSteps), nameof(Code), nameof(HasCode), nameof(IsTooLate), nameof(IsWaiting))]
    public partial AccountItem? Account { get; private set; }

    /// <summary>How long the code on screen has left. The view calls `UpdateCountdown` every second.</summary>
    [ObservableProperty]
    public partial string Countdown { get; private set; } = "";

    /// <summary>What the user has to write, if the channel asks for it.</summary>
    public LoginFormViewModel Form { get; } = new(core);

    public bool IsActive => Account != null;

    public string Title => Account?.LinkTitle ?? "";

    /// <summary>What to do, numbered.</summary>
    public IReadOnlyList<string> Steps => [.. (Account?.LinkSteps ?? []).Select((step, index) => $"{index + 1}. {step}")];

    public bool HasSteps => Account?.LinkSteps.Length > 0;

    public string? Code => (Account?.LoginStep as LoginStep.Scan)?.Code;
    public bool HasCode => Code != null;
    public bool IsTooLate => Account?.LoginStep is LoginStep.StartAgain;
    public bool IsWaiting => Account?.LoginStep is LoginStep.Wait;

    public void Show(AccountItem? account)
    {
        var isShown = account == null ? Account == null : Account?.IsSameAs(account) ?? false;
        if (!isShown) Account = account;
        Form.Show(account);
        UpdateCountdown(DateTimeOffset.UtcNow);
    }

    public void UpdateCountdown(DateTimeOffset now)
    {
        if (Account?.LoginStep is not LoginStep.Scan scan) return;
        Countdown = Texts.T(TextKey.ExpiresIn, Format.Duration(scan.ExpiresAt - now.ToUnixTimeSeconds()));
    }

    /// <summary>After it was too late.</summary>
    public void StartAgain()
    {
        if (Account != null) core.Link(Account.Channel);
    }

    /// <summary>Go back to having no account.</summary>
    public void Cancel()
    {
        if (Account != null) core.CancelLinking(Account.Channel);
    }
}
