using System.Collections.Generic;
using System.Linq;
using CommunityToolkit.Mvvm.ComponentModel;
using uniffi.xat_core;

namespace Xat.ViewModels;

/// <summary>The form that a channel asks to fill in to log in.</summary>
public sealed partial class LoginFormViewModel(ICore core) : ObservableObject
{
    string? _channel;

    /// <summary>Empty when the channel does not ask for a form.</summary>
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(IsActive))]
    public partial IReadOnlyList<LoginFieldRow> Fields { get; private set; } = [];

    /// <summary>Why what the user wrote last is not enough.</summary>
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(HasError))]
    public partial string Error { get; private set; } = "";

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(CanSubmit))]
    public partial bool IsSending { get; private set; }

    public bool IsActive => Fields.Count > 0;
    public bool HasError => Error.Length > 0;
    public bool CanSubmit => !IsSending;

    /// <summary>What the user wrote stays while the channel asks for the same, and is forgotten after that.</summary>
    public void Show(AccountItem? account)
    {
        var step = account?.LoginStep as LoginStep.Fill;
        var asked = step?.Fields ?? [];
        if (account?.Channel != _channel || !IsShowing(asked)) Fields = [.. asked.Select(f => new LoginFieldRow(f))];
        _channel = account?.Channel;
        Error = step?.Error ?? "";
        IsSending = step?.IsSending ?? false;
    }

    public void Submit()
    {
        if (_channel != null) core.SubmitLogin(_channel, [.. Fields.Select(f => f.Answer)]);
    }

    bool IsShowing(LoginField[] asked) =>
        asked.Length == Fields.Count && Fields.Zip(asked).All(pair => pair.First.Shows(pair.Second));
}
