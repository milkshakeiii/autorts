using UnityEngine;
using Steamworks;
using BrainCloud;
using System;
using System.Net;

public class NetworkSetup : MonoBehaviour
{
    private BrainCloudWrapper _bc;

    byte[] m_SessionTicket = new byte[1024];
    private uint m_ticketSize;
    private HAuthTicket authTicket;

    private void Start()
    {
        InitializeBrainCloudWrapper();

        if (SteamManager.Initialized)
        {
            SignInWithSteam();
        }
        void SignInWithSteam()
        {
            SteamNetworkingIdentity identity = new();
            authTicket = SteamUser.GetAuthSessionTicket(m_SessionTicket, 1024, out m_ticketSize, ref identity);
        }
    }

    void Update()
    {
        if (authTicket != HAuthTicket.Invalid && m_ticketSize > 0)
        {
            authTicket = HAuthTicket.Invalid;
            string authToken = BitConverter.ToString(m_SessionTicket, 0, (int)m_ticketSize).Replace("-", string.Empty);
            Debug.Log(" Steam username: " + SteamFriends.GetPersonaName());
            Debug.Log(" Steam ID: " + SteamUser.GetSteamID());
            Debug.Log(" Session Ticket: " + authToken);
            AuthenticateWithSteam(SteamUser.GetSteamID().ToString(), authToken);
        }
    }

    public void InitializeBrainCloudWrapper()
    {
        // Initialize BrainCloud Wrapper Unity
        GameObject go = new GameObject();
        _bc = go.AddComponent<BrainCloudWrapper>();
        _bc.Init(); // extra data, such as: _appId, _secret and _appVersion, is taken from the brainCloud Unity Plugin.
        DontDestroyOnLoad(go); // keep the brainCloud game object through scene changes
    }

    private void AuthenticateWithSteam(string steamId, string sessionTicket)
    {
        bool forceCreate = true;

        SuccessCallback successCallback = (response, cbObject) =>
        {
            Debug.Log(string.Format("[Authenticate Success] {0}", response));
        };
        FailureCallback failureCallback = (status, code, error, cbObject) =>
        {
            Debug.Log(string.Format("[Authenticate Failed] {0}  {1}  {2}", status, code, error));
        };

        _bc.AuthenticateSteam(
            steamId, sessionTicket, forceCreate,
            successCallback, failureCallback);
    }
}
