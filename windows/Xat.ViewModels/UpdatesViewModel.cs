using System;
using System.Diagnostics;
using System.Threading.Tasks;
using CommunityToolkit.Mvvm.ComponentModel;
using uniffi.xat_core;

namespace Xat.ViewModels;

/// <summary>The new version of Xat: looking for it, and whether it is ready to install.</summary>
public sealed partial class UpdatesViewModel(IUpdates updates) : ObservableObject
{
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(CanCheck), nameof(Message), nameof(HasMessage))]
    public partial UpdateState State { get; private set; }

    /// <summary>The version that is downloaded, waiting for a restart.</summary>
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(IsReady), nameof(IsCheckVisible), nameof(Message), nameof(HasMessage), nameof(ReadyMessage))]
    public partial string? ReadyVersion { get; private set; }

    public bool IsReady => ReadyVersion != null;
    public bool IsCheckVisible => updates.CanUpdate && !IsReady;
    public bool CanCheck => State != UpdateState.Checking;
    public string ReadyMessage => ReadyVersion is string version ? Texts.T(TextKey.UpdateReady, version) : "";
    public string Message => IsReady ? ReadyMessage : State switch
    {
        UpdateState.Checking => Texts.T(TextKey.CheckingForUpdates),
        UpdateState.UpToDate => Texts.T(TextKey.UpToDate),
        UpdateState.Failed => Texts.T(TextKey.UpdateCheckFailed),
        _ => "",
    };
    public bool HasMessage => Message.Length > 0;

    public void ShowReady(string version) => ReadyVersion = version;

    /// <summary>The user asks for it, so say how it went.</summary>
    public async Task CheckAsync()
    {
        State = UpdateState.Checking;
        try
        {
            if (await updates.DownloadNewestAsync() is not string version)
            {
                State = UpdateState.UpToDate;
                return;
            }
            ShowReady(version);
            State = UpdateState.NotChecked;
        }
        catch (Exception ex)
        {
            Debug.WriteLine(ex);
            State = UpdateState.Failed;
        }
    }
}
