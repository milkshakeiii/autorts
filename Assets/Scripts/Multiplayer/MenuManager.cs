using BrainCloud;
using TMPro;
using System.Collections.Generic;
using UnityEngine;
using Steamworks;
using System.Linq;
using System.Text;
using System;
using BrainCloud.JsonFx.Json;

public class MenuManager : MonoBehaviour
{
    public TMP_Text ratingText;
    public TMP_Text statusText;
    public GameObject enableAfterRatingRetrieved;

    private int rating;

    // Start is called once before the first execution of Update after the MonoBehaviour is created
    void Start()
    {
        GetCurrentMMR();
    }

    private void GetCurrentMMR()
    {
        SuccessCallback successCallback = (response, cbObject) =>
        {
            Debug.Log(string.Format("Success | {0}", response));
            Dictionary<string, object> jsonMessage = (Dictionary<string, object>)BrainCloud.JsonFx.Json.JsonReader.Deserialize(response);
            Dictionary<string, object> jsonData = (Dictionary<string, object>)jsonMessage["data"];
            Dictionary<string, object> stats = (Dictionary<string, object>)jsonData["statistics"];
            rating = (int)stats["mmr"];
            ratingText.text = "Your rating: " + rating.ToString();
            enableAfterRatingRetrieved.SetActive(true);
        };
        FailureCallback failureCallback = (status, code, error, cbObject) =>
        {
            Debug.Log(string.Format("Failed | {0}  {1}  {2}", status, code, error));
        };

        NetworkSetup._bc.PlayerStatisticsService.ReadAllUserStats(successCallback, failureCallback);
    }

    // Update is called once per frame
    void Update()
    {
        
    }

    private Dictionary<string, object> MatchmakingAlgo()
    {
        Dictionary<string, object> algo = new ()
        {
            { "strategy", "ranged-absolute" },
            { "alignment", "center" },
            { "ranges", new object[] {100f, 200f, 2000f} }
        };

        return algo;
    }

    public void FindGame()
    {
        string lobbyType = "1v1";
        int maxSteps = 3;
        string[] otherUserCxIds = { };

        Dictionary<string, object> algo = MatchmakingAlgo();

        SuccessCallback successCallback = (response, cbObject) =>
        {
            Debug.Log(string.Format("Success | {0}", response));
        };
        FailureCallback failureCallback = (status, code, error, cbObject) =>
        {
            Debug.Log(string.Format("Failed | {0}  {1}  {2}", status, code, error));
        };

        NetworkSetup._bc.RTTService.RegisterRTTLobbyCallback(OnLobbyCallback);
        NetworkSetup._bc.LobbyService.FindOrCreateLobby(
            lobbyType,
            rating,
            maxSteps,
            algo,
            new Dictionary<string, object>(),
            true,
            new Dictionary<string, object>(),
            null,
            new Dictionary<string, object>(),
            otherUserCxIds,
            successCallback,
            failureCallback,
            null
        );

        statusText.text = "Connecting...";
    }

    private RelayConnectOptions connectOptions = new RelayConnectOptions();
    // Change this to try different connection type
    private RelayConnectionType connectionType = RelayConnectionType.UDP;

    private void OnLobbyCallback(string jsonResponse)
    {
        var response =
            JsonReader.Deserialize<Dictionary<string, object>>(jsonResponse);
        Debug.Log("OnLobbyCallback: " + jsonResponse);
        statusText.text = response["operation"] as string;
        Dictionary<string, object> data = response["data"] as Dictionary<string, object>;
        if (response["operation"] as string == "ROOM_PROGRESS")
        {
            statusText.text = data["msg"] as string + "...";
        }

        switch (response["operation"] as string)
        {
            case "DISBANDED":
                var reason = data["reason"]
                    as Dictionary<string, object>;
                var reasonCode = (int)reason["code"];
                if (reasonCode == ReasonCodes.RTT_ROOM_READY)
                    ConnectToRelay();
                else
                    OnFailed(0, 0, "DISBANDED != RTT_ROOM_READY", null);
                break;

            // ROOM_READY contains information on how to connect to the 
            // relay server.
            case "ROOM_READY":
                var connectData = data["connectData"]
                    as Dictionary<string, object>;
                var ports = connectData["ports"]
                    as Dictionary<string, object>;

                connectOptions.ssl = false;
                connectOptions.host = connectData["address"] as string;

                if (connectionType == RelayConnectionType.WEBSOCKET)
                    connectOptions.port = (int)ports["ws"];
                else if (connectionType == RelayConnectionType.TCP)
                    connectOptions.port = (int)ports["tcp"];
                else if (connectionType == RelayConnectionType.UDP)
                    connectOptions.port = (int)ports["udp"];

                connectOptions.passcode = data["passcode"] as string;
                connectOptions.lobbyId = data["lobbyId"] as string;
                break;
        }
    }

    private void ConnectToRelay()
    {
        NetworkSetup._bc.RelayService.RegisterSystemCallback(SystemCallback);
        NetworkSetup._bc.RelayService.RegisterRelayCallback(OnRelayCallback);
        NetworkSetup._bc.RelayService.Connect(connectionType, connectOptions, OnRelayConnected, OnFailed);
    }

    private void OnRelayCallback(short netid, byte[] data)
    {
        string message = Encoding.ASCII.GetString(data, 0, data.Length);
        Debug.Log(netid.ToString() + " relayCallback: " + message);
    }

    private void OnFailed(int status, int reasonCode,
                     string jsonError, object cbObject)
    {
        Debug.Log("Error: " + jsonError);
        statusText.text = "Failed to connect";
    }

    private void OnRelayConnected(string jsonResponse, object cbObject)
    {
        Debug.Log("On Relay Connected");
        statusText.text = "Relay connected...";

        StartCoroutine(RepeatedlySayHello());
    }

    private System.Collections.IEnumerator RepeatedlySayHello()
    {
        while (true)
        {
            yield return new WaitForSeconds(5);

            short myNetId = NetworkSetup._bc.RelayService.GetNetIdForProfileId(
                NetworkSetup._bc.Client.AuthenticationService.ProfileId);
            byte[] bytes = Encoding.ASCII.GetBytes("Hello World!");
            NetworkSetup._bc.RelayService.Send(bytes, (ulong)myNetId, true, true,
                                 BrainCloudRelay.CHANNEL_HIGH_PRIORITY_1);
        }
    }

    private void SystemCallback(string json)
    {
        Console.WriteLine("systemCallback: " + json);
    }
}
