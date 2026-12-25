namespace Xat.ViewModels;

/// <summary>How the last search for a new version went.</summary>
public enum UpdateState
{
    NotChecked,
    Checking,
    UpToDate,
    Failed,
}
